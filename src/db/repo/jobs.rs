use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum JobStatus {
    Queued,
    Claimed,
    Running,
    Failed,
    Finished,
    Stale,
}

#[derive(Debug, sqlx::FromRow)]
pub struct Job {
    pub id: Uuid,
    pub app_id: Uuid,
    pub status: JobStatus,
    pub created_at: DateTime<Utc>,
    pub claimed_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Clone)]
pub struct JobRepository {
    pool: SqlitePool,
}

impl JobRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /*
     * Adds a job to the queue and returns the job id
     * Called by the API handler; the worker then claims the job later
     */
    pub async fn enqueue(&self, app_id: Uuid) -> Result<Uuid, sqlx::Error> {
        let id = Uuid::new_v4();

        sqlx::query("INSERT INTO jobs (id, app_id, created_at) VALUES (?, ?, ?)")
            .bind(id)
            .bind(app_id)
            .bind(Utc::now())
            .execute(&self.pool)
            .await?;

        Ok(id)
    }

    /* Claims the oldest queued job, or returns `None` if the queue is empty
     * First in First out order
     */
    pub async fn claim_next_job(&self) -> Result<Option<Job>, sqlx::Error> {
        sqlx::query_as::<_, Job>(
            "UPDATE jobs SET status = 'claimed', claimed_at = ?
             WHERE seq = (
                 SELECT seq FROM jobs WHERE status = 'queued' ORDER BY seq LIMIT 1
             )
             RETURNING id, app_id, status, created_at, claimed_at, finished_at",
        )
        .bind(Utc::now())
        .fetch_optional(&self.pool)
        .await
    }
}
