/*!
 * The database handle: opens SQLite, runs migrations, and hands out
 * repositories. The pool never leaves the `db` module tree, so code outside
 * it cannot run SQL.
 */

use std::path::Path;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use super::errors::DbError;
use super::repo::{AppRepo, DeploymentRepo, JobRepository};

/**
 * Handle to the database. Cheap to clone: the pool is reference-counted.
 */
#[derive(Debug, Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /**
     * Opens (creating if needed) the SQLite file at `path`, creating its
     * parent directory too, and applies any pending migrations.
     *
     * # Errors
     *
     * Returns `DbError::Internal` if the file can't be opened or a migration
     * fails.
     */
    pub async fn open(path: &Path) -> Result<Self, DbError> {
        const MAX_CONNECTIONS: u32 = 5;
        const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| DbError::Internal(e.to_string()))?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(BUSY_TIMEOUT);

        let pool = SqlitePoolOptions::new()
            .max_connections(MAX_CONNECTIONS)
            .connect_with(options)
            .await?;

        sqlx::migrate!("./src/db/migrations").run(&pool).await?;
        Ok(Database { pool })
    }

    /** Queries and changes to apps. */
    pub fn apps(&self) -> AppRepo<'_> {
        AppRepo::new(&self.pool)
    }

    /** Queries and changes to deployments. */
    pub fn deployments(&self) -> DeploymentRepo<'_> {
        DeploymentRepo::new(&self.pool)
    }

    /** The job queue the background worker claims deployments from. */
    pub fn jobs(&self) -> JobRepository {
        JobRepository::new(self.pool.clone())
    }
}
