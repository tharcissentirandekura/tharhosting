/*!
 * Background worker: claims jobs from the queue and runs them with the deployer.
 */

use std::time::Duration;

use uuid::Uuid;

use crate::db::{Job, JobRepository};
use crate::services::AppOperationCoordinator;
use crate::services::Deployer;
use crate::services::coordinator::OperationPermit;

/**
 * Runs queued deployment jobs one at a time.
 */
pub struct JobWorker {
    job_queue: JobRepository,
    deployer: Deployer,
    /** Shared with the services, so a job never runs while the API changes the same app. */
    operations: AppOperationCoordinator,
}

impl JobWorker {
    /**
     * Creates a job worker. `operations` must be the same coordinator the
     * services use, or the per-app lock protects nothing.
     */
    pub fn new(
        job_queue: JobRepository,
        deployer: Deployer,
        operations: AppOperationCoordinator,
    ) -> Self {
        Self {
            job_queue,
            deployer,
            operations,
        }
    }

    /**
     * Runs forever, claiming and processing one job at a time.
     *
     * Sleeps when the queue is empty, and backs off longer after a database
     * error so a broken database isn't hammered in a tight loop.
     */
    pub async fn run(&self) {
        const IDLE_DELAY: Duration = Duration::from_secs(1);
        const ERROR_DELAY: Duration = Duration::from_secs(5);

        loop {
            match self.job_queue.claim_next_job().await {
                Ok(Some(job)) => {
                    if let Err(e) = self.process(&job).await {
                        log::error!("could not record outcome of job {}: {e}", job.id);
                        tokio::time::sleep(ERROR_DELAY).await;
                    }
                }
                Ok(None) => tokio::time::sleep(IDLE_DELAY).await,
                Err(e) => {
                    log::error!("could not claim next job: {e}");
                    tokio::time::sleep(ERROR_DELAY).await;
                }
            }
        }
    }

    /**
     * Runs one claimed job and records its outcome.
     *
     * Holds the app's operation permit from before the job is marked running
     * until it is marked finished or failed.
     *
     * # Errors
     *
     * Returns an error if the job's status could not be updated.
     */
    async fn process(&self, job: &Job) -> Result<(), sqlx::Error> {
        let permit = self.wait_for_permit(job.app_id).await;

        if !self.job_queue.mark_running(job.id).await? {
            log::warn!("job {} is no longer claimed; skipping it", job.id);
            return Ok(());
        }

        let outcome = self
            .deployer
            .run(job.app_id, job.deployment_id, job.previous_status.into())
            .await;

        let recorded = match outcome {
            Ok(()) => self.job_queue.mark_finished(job.id).await?,
            Err(message) => {
                log::warn!("job {} failed: {message}", job.id);
                self.job_queue.mark_failed(job.id, &message).await?
            }
        };

        if !recorded {
            log::warn!(
                "job {} changed state while running; outcome not recorded",
                job.id
            );
        }

        // Released only now, after the outcome is recorded.
        drop(permit);
        Ok(())
    }

    /**
     * Waits until no other operation is running on the app, then takes the
     * app's permit.
     *
     * Somehow similar to sleeplock
     */
    async fn wait_for_permit(&self, app_id: Uuid) -> OperationPermit {
        const RETRY_DELAY: Duration = Duration::from_millis(500);

        loop {
            if let Some(permit) = self.operations.try_acquire(app_id) {
                return permit;
            }
            tokio::time::sleep(RETRY_DELAY).await;
        }
    }
}
