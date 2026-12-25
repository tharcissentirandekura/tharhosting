use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

use crate::db::model::DbAppStatus;
use crate::domain::app::AppStatus;

/**
 * Where a job is in the queue.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum JobStatus {
    /** Waiting for a worker. */
    Queued,
    /** Taken by a worker, which may still be waiting for the app to be free. */
    Claimed,
    Running,
    Failed,
    Finished,
    /** Not used at the moment: nothing sets it. */
    Stale,
}

/**
 * A queued request to run one deployment, and how far it has got.
 */
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Job {
    pub id: Uuid,
    pub app_id: Uuid,
    pub deployment_id: Uuid,
    /** The app's status before this deploy, restored if the deploy fails early. */
    pub previous_status: DbAppStatus,
    pub status: JobStatus,
    /** How many times a worker has claimed this job, including this one. */
    pub attempts: i64,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub claimed_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

/**
 * Repository for jobs. Get one from [`Database::jobs`](crate::db::database::Database::jobs).
 */
#[derive(Clone)]
pub struct JobRepository {
    pool: SqlitePool,
}

impl JobRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /**
     * Adds a job inside the caller's transaction and returns its id, so the
     * job and the deployment it runs are saved together or not at all.
     */
    pub(in crate::db) async fn enqueue_in(
        conn: &mut SqliteConnection,
        app_id: Uuid,
        deployment_id: Uuid,
        previous_status: AppStatus,
    ) -> Result<Uuid, sqlx::Error> {
        let id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO jobs (id, app_id, deployment_id, previous_status, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(app_id)
        .bind(deployment_id)
        .bind(DbAppStatus::from(previous_status))
        .bind(Utc::now())
        .execute(conn)
        .await?;

        Ok(id)
    }

    /// Returns a job by ID, or `None` if it doesn't exist.
    pub async fn find(&self, job_id: Uuid) -> Result<Option<Job>, sqlx::Error> {
        sqlx::query_as::<_, Job>(
            "SELECT id, app_id, deployment_id, previous_status, status, attempts, error, created_at, claimed_at, finished_at
             FROM jobs WHERE id = ?",
        )
        .bind(job_id)
        .fetch_optional(&self.pool)
        .await
    }

    /**
     * The most recent jobs, newest first, optionally only those of one app or
     * in one status.
     * Capped, because every deploy ever made leaves a job behind.
     */
    pub async fn list(
        &self,
        app_id: Option<Uuid>,
        status: Option<JobStatus>,
    ) -> Result<Vec<Job>, sqlx::Error> {
        const MAX_JOBS: i64 = 100;

        sqlx::query_as::<_, Job>(
            "SELECT id, app_id, deployment_id, previous_status, status, attempts, error, created_at, claimed_at, finished_at
             FROM jobs
             WHERE (?1 IS NULL OR app_id = ?1) AND (?2 IS NULL OR status = ?2)
             ORDER BY seq DESC LIMIT ?3",
        )
        .bind(app_id)
        .bind(status)
        .bind(MAX_JOBS)
        .fetch_all(&self.pool)
        .await
    }

    /// Claims the oldest queued job, or returns `None` if the queue is empty.
    pub async fn claim_next_job(&self) -> Result<Option<Job>, sqlx::Error> {
        sqlx::query_as::<_, Job>(
            "UPDATE jobs SET status = 'claimed', claimed_at = ?, attempts = attempts + 1
             WHERE seq = (
                 SELECT seq FROM jobs WHERE status = 'queued' ORDER BY seq LIMIT 1
             )
             RETURNING id, app_id, deployment_id, previous_status, status, attempts, error, created_at, claimed_at, finished_at",
        )
        .bind(Utc::now())
        .fetch_optional(&self.pool)
        .await
    }

    /// Marks a claimed job as running.
    ///
    /// Returns `false` if the job doesn't exist or isn't claimed.
    pub async fn mark_running(&self, job_id: Uuid) -> Result<bool, sqlx::Error> {
        let result =
            sqlx::query("UPDATE jobs SET status = 'running' WHERE id = ? AND status = 'claimed'")
                .bind(job_id)
                .execute(&self.pool)
                .await?;

        Ok(result.rows_affected() == 1)
    }

    /**
     * Marks a running job as finished inside the caller's transaction, so it
     * is saved together with the deployment's result.
     *
     * Returns `false` if the job doesn't exist or isn't running.
     */
    pub(in crate::db) async fn mark_finished_in(
        conn: &mut SqliteConnection,
        job_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE jobs SET status = 'finished', finished_at = ?
             WHERE id = ? AND status = 'running'",
        )
        .bind(Utc::now())
        .bind(job_id)
        .execute(conn)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /**
     * Updates `previous_status` on the app's queued jobs, inside the caller's
     * transaction. Returns `false` if the app has none.
     */
    pub(in crate::db) async fn set_previous_status_in(
        conn: &mut SqliteConnection,
        app_id: Uuid,
        status: AppStatus,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE jobs SET previous_status = ? WHERE app_id = ? AND status = 'queued'",
        )
        .bind(DbAppStatus::from(status))
        .bind(app_id)
        .execute(conn)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Marks a claimed or running job as failed and saves the reason.
    ///
    /// Returns `false` if the job doesn't exist or isn't claimed or running.
    pub async fn mark_failed(&self, job_id: Uuid, error: &str) -> Result<bool, sqlx::Error> {
        let mut conn = self.pool.acquire().await?;
        Self::mark_failed_in(&mut conn, job_id, error).await
    }

    /**
     * Like `mark_failed`, but inside the caller's transaction, so it is saved
     * together with the deployment's result.
     */
    pub(in crate::db) async fn mark_failed_in(
        conn: &mut SqliteConnection,
        job_id: Uuid,
        error: &str,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE jobs SET status = 'failed', error = ?, finished_at = ?
             WHERE id = ? AND status IN ('claimed', 'running')",
        )
        .bind(error)
        .bind(Utc::now())
        .bind(job_id)
        .execute(conn)
        .await?;

        Ok(result.rows_affected() == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "src/db/migrations")]
    async fn claiming_an_empty_queue_returns_none(pool: SqlitePool) {
        let job_queue = JobRepository::new(pool);
        let claimed_job = job_queue.claim_next_job().await.unwrap();
        assert!(claimed_job.is_none());
    }
}
