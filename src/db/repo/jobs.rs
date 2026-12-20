use sqlx::SqlitePool;
//TODO: in progress file for job queue processor
pub struct JobRepository<'a>{
    pool: &'a SqlitePool,
}

impl<'a> JobRepository<'a>{
    pub fn new (pool: &'a SqlitePool)-> Self{
        JobRepository{
            pool
        }
    }

    pub fn enqueue(&self, app_id: Uuid,) -> Result<(),sqx::Error>{
        let query_command = "INSERT INTO jobs (app_id, status) VALUES (?, 'enqueued')";
        sqlx::query(SQL)
            .bind(app_id)
            .execute(&self.pool)
            .await?;
        Ok(())

    }
}