/*!
 * Background worker: claims jobs from the queue, runs them with the deployer,
 * and saves the results.
 */

use std::sync::Arc;
use std::time::Duration;

use uuid::Uuid;

use crate::config::Config;
use crate::db::errors::DbError;
use crate::db::{Database, Job};
use crate::domain::app::{App, AppStatus};
use crate::services::coordinator::OperationPermit;
use crate::services::{AppOperationCoordinator, DeployFailure, Deployer, Release};
use crate::storage::{DeployLogStore, DeployLogging};

/**
 * Runs queued deployment jobs one at a time.
 */
pub struct JobWorker {
    db: Database,
    config: Arc<Config>,
    logs: DeployLogStore,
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
        db: Database,
        config: Arc<Config>,
        logs: DeployLogStore,
        deployer: Deployer,
        operations: AppOperationCoordinator,
    ) -> Self {
        Self {
            db,
            config,
            logs,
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
            match self.db.jobs().claim_next_job().await {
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
     * Runs one claimed job and saves its result.
     *
     * Nothing runs unless the deployment is still queued: one that already
     * succeeded or failed is left as it is, and only the job fails.
     *
     * Holds the app's operation permit from before the job is marked running
     * until the result is saved.
     *
     * # Errors
     *
     * Returns an error if the job's status or result could not be saved.
     */
    async fn process(&self, job: &Job) -> Result<(), DbError> {
        let permit = self.wait_for_permit(job.app_id).await;

        if !self.db.jobs().mark_running(job.id).await? {
            log::warn!("job {} is no longer claimed; skipping it", job.id);
            return Ok(());
        }

        let app = self.load_app(job.app_id).await;

        let not_started = match self.db.deployments().mark_building(job.deployment_id).await {
            Ok(true) => None,
            Ok(false) => Some("deployment is no longer queued".to_string()),
            Err(e) => Some(format!("could not mark deployment as building: {e}")),
        };
        if let Some(reason) = not_started {
            log::warn!("deployment {} did not run: {reason}", job.deployment_id);
            self.db.jobs().mark_failed(job.id, &reason).await?;
            return Ok(());
        }

        let result = self.deploy(app, job.deployment_id).await;

        if !self.save_result(job, result).await? {
            log::warn!(
                "job {} changed state while running; result not saved",
                job.id
            );
        }

        // Released only now, after the result is saved.
        drop(permit);
        Ok(())
    }

    /** Loads the app to deploy, or says why it can't be. */
    async fn load_app(&self, app_id: Uuid) -> Result<App, DeployFailure> {
        match self.db.apps().get(app_id).await {
            Ok(Some(app)) => Ok(app),
            Ok(None) => Err("app was deleted".to_string().into()),
            Err(e) => Err(e.to_string().into()),
        }
    }

    /**
     * Runs the deployment, with its outcome as the last line of the deploy log.
     *
     * If the deploy log can't be opened, the deployment fails before any step
     * runs: a deploy whose output nobody can read is impossible to debug.
     */
    async fn deploy(
        &self,
        app: Result<App, DeployFailure>,
        deployment_id: Uuid,
    ) -> Result<Release, DeployFailure> {
        let log = self
            .logs
            .open(deployment_id)
            .map_err(|e| format!("cannot open deploy log: {e}"))?;

        let result = match app {
            Ok(app) => self.run_steps(&app, deployment_id, &log).await,
            Err(failure) => Err(failure),
        };

        match &result {
            Ok(_) => log.write_line("==> deploy succeeded"),
            Err(failure) => log.write_line(&format!("==> deploy failed: {}", failure.message)),
        }
        result
    }

    /** Runs the deployer, then tells the user where the app is live. */
    async fn run_steps(
        &self,
        app: &App,
        deployment_id: Uuid,
        log: &DeployLogging,
    ) -> Result<Release, DeployFailure> {
        let release = self.deployer.run(app, deployment_id, log).await?;

        log.write_line(&format!(
            "==> live at http://{}:{}",
            self.config.public_host, app.host_port
        ));
        Ok(release)
    }

    /**
     * Saves the result on the deployment, the app and the job together.
     * Returns `false`, saving nothing, if the job is no longer running.
     */
    async fn save_result(
        &self,
        job: &Job,
        result: Result<Release, DeployFailure>,
    ) -> Result<bool, DbError> {
        let deployments = self.db.deployments();

        match result {
            Ok(release) => {
                log::info!("deployment {} succeeded", job.deployment_id);

                deployments
                    .mark_succeeded(job, release.commit, release.image)
                    .await
            }
            Err(failure) => {
                log::warn!(
                    "deployment {} failed: {}",
                    job.deployment_id,
                    failure.message
                );

                let app_status = status_after_failure(&failure, job.previous_status.into());
                deployments
                    .mark_failed(job, &failure.message, app_status)
                    .await
            }
        }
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

    pub fn config(&self) -> &Config {
        &self.config
    }
}

/**
 * The app's status after a failed deploy. If the previous container wasn't
 * touched, the app is still running or stopped, as it was before.
 */
fn status_after_failure(failure: &DeployFailure, previous_status: AppStatus) -> AppStatus {
    match (failure.container_replaced, previous_status) {
        (false, AppStatus::Running | AppStatus::Stopped) => previous_status,
        _ => AppStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(container_replaced: bool) -> DeployFailure {
        DeployFailure {
            message: "failed".into(),
            container_replaced,
        }
    }

    #[test]
    fn failure_before_replacing_the_container_restores_the_status() {
        for status in [AppStatus::Running, AppStatus::Stopped] {
            assert_eq!(status_after_failure(&failure(false), status), status);
        }

        // Nothing was serving before, so there is nothing to restore.
        for status in [AppStatus::Created, AppStatus::Deploying, AppStatus::Failed] {
            assert_eq!(
                status_after_failure(&failure(false), status),
                AppStatus::Failed
            );
        }
    }

    #[test]
    fn failure_after_replacing_the_container_marks_the_app_failed() {
        for status in [AppStatus::Running, AppStatus::Stopped] {
            assert_eq!(
                status_after_failure(&failure(true), status),
                AppStatus::Failed
            );
        }
    }
}
