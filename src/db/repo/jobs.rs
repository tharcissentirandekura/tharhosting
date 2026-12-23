use sqlx::SqlitePool;
use uuid::Uuid;
//TODO: in progress file for job queue processor
pub struct JobRepository {
    pool: SqlitePool,
}

impl JobRepository {
    pub fn new(pool: SqlitePool) -> Self {
        JobRepository { pool }
    }

    pub async fn enqueue(&self, app_id: Uuid) -> Result<(), sqlx::Error> {
        let query_command = "INSERT INTO jobs (app_id, status) VALUES (?, 'enqueued')";
        sqlx::query(query_command)
            .bind(app_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
