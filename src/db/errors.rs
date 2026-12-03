/*!
 * Errors from the database layer. Nothing outside `db` sees `sqlx::Error`.
 */

/**
 * A database failure, reduced to what callers can act on.
 *
 * "Not found" is not an error here: lookups return `Option`, and the caller
 * decides whether a missing row means 404.
 */
#[derive(Debug)]
pub enum DbError {
    /** A UNIQUE constraint failed; holds the column, e.g. `apps.name`. */
    Conflict(String),
    /** Anything else: connection, decoding, migrations. */
    Internal(String),
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::Conflict(column) => write!(f, "{column} is already taken"),
            DbError::Internal(m) => write!(f, "database error: {m}"),
        }
    }
}

impl std::error::Error for DbError {}

/**
 * Classifies a sqlx error. Unique violations become `Conflict` so the API can
 * answer 409; everything else is `Internal`.
 */
impl From<sqlx::Error> for DbError {
    fn from(e: sqlx::Error) -> Self {
        const UNIQUE_PREFIX: &str = "UNIQUE constraint failed: ";
        if let sqlx::Error::Database(db) = &e
            && db.is_unique_violation()
        {
            let column = db.message().trim_start_matches(UNIQUE_PREFIX);
            return DbError::Conflict(column.to_string());
        }
        DbError::Internal(e.to_string())
    }
}

/** A failed migration is an internal error: the server can't start. */
impl From<sqlx::migrate::MigrateError> for DbError {
    fn from(e: sqlx::migrate::MigrateError) -> Self {
        DbError::Internal(e.to_string())
    }
}
