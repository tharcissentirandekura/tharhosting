/*!
 * Job service: lets the API look at the job queue. Jobs are queued by the
 * deployment service and run by the background `JobWorker`.
 */

use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::db::errors::DbError;
use crate::db::{Database, Job, JobStatus};

/**
 * Reads jobs from the queue.
 */
#[derive(Clone)]
pub struct JobService {
    db: Database,
}

impl JobService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /**
     * Returns the most recent jobs, newest first, optionally only those in
     * `status`.
     */
    pub async fn list(&self, status: Option<JobStatus>) -> ApiResult<Vec<Job>> {
        let jobs = self.db.jobs().list(None, status).await;
        Ok(jobs.map_err(DbError::from)?)
    }

    /**
     * Like `list`, but only the jobs of one application.
     */
    pub async fn list_for_app(
        &self,
        app_id: Uuid,
        status: Option<JobStatus>,
    ) -> ApiResult<Vec<Job>> {
        let jobs = self.db.jobs().list(Some(app_id), status).await;
        Ok(jobs.map_err(DbError::from)?)
    }

    /**
     * Returns a job by its UUID.
     */
    pub async fn get(&self, id: Uuid) -> ApiResult<Job> {
        let job = self.db.jobs().find(id).await.map_err(DbError::from)?;
        job.ok_or(AppError::NotFound("job"))
    }
}
