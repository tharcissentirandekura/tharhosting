use sqlx::SqlitePool;
//TODO: in progress file for job queue processor
pub struct JobRepository {
    pool: SqlitePool,
}

impl JobRepository {
    pub fn new (pool: SqlitePool)-> Self{
        JobRepository{
            pool
        }
    }

    pub async fn enqueue(&self, app_id: Uuid,) -> Result<(),sqx::Error>{
        let query_command = "INSERT INTO jobs (app_id, status) VALUES (?, 'enqueued')";
        sqlx::query(SQL)
            .bind(app_id)
            .execute(&self.pool)
            .await?;
        Ok(())

    }
}