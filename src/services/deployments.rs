/*!
 * Deployment service: the API's side of deployments. It queues new ones and
 * looks up their status, history and logs. It never runs a deployment: the
 * background `JobWorker` does that, and saves the result.
 */

use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::db::database::Database;
use crate::db::model::{Deployment, DeploymentStatus, Trigger};
use crate::services::AppOperationCoordinator;
use crate::storage::DeployLogStore;

/**
 * Queues deployments and reads back what happened to them.
 */
#[derive(Clone)]
pub struct DeploymentService {
    db: Database,
    operations: AppOperationCoordinator,
    logs: DeployLogStore,
}

/**
 * A chunk of a deployment's log, the offset to use for the next read, and
 * whether the deployment has finished (so no more output will come).
 */
pub struct DeploymentLogChunk {
    pub bytes: Vec<u8>,
    pub next_offset: u64,
    pub done: bool,
}

impl DeploymentService {
    /**
     * Creates the service. `operations` must be the same coordinator the
     * worker uses, or the per-app lock protects nothing.
     */
    pub fn new(db: Database, operations: AppOperationCoordinator, logs: DeployLogStore) -> Self {
        Self {
            db,
            operations,
            logs,
        }
    }

    /**
     * Records a deployment and queues the job that runs it, then returns
     * without waiting for the deploy.
     *
     * The application is marked as deploying immediately. Deployments of the
     * same application can queue up; the worker runs them in order.
     *
     * # Errors
     *
     * Returns an error if the application does not exist, another operation
     * is in progress on it (such as a deploy that is already running), or
     * persistence fails.
     */
    pub async fn deploy(&self, app_id: Uuid, trigger: Trigger) -> Result<Deployment, AppError> {
        // Held only while recording, so a concurrent delete can't interleave
        // with it. The worker takes its own permit when it runs the job.
        let _permit = self
            .operations
            .try_acquire(app_id)
            .ok_or_else(|| AppError::Conflict("another operation is in progress".into()))?;

        let deployment = Deployment::new(app_id, trigger);
        self.record_begin(&deployment).await?;

        Ok(deployment)
    }

    /**
     * Returns a deployment by its UUID.
     */
    pub async fn get(&self, id: Uuid) -> ApiResult<Deployment> {
        self.db
            .deployments()
            .get(id)
            .await?
            .ok_or(AppError::NotFound("deployment"))
    }

    /**
     * Returns an application's deployment history.
     */
    pub async fn list_for_app(&self, app_id: Uuid) -> ApiResult<Vec<Deployment>> {
        Ok(self.db.deployments().list_for_app(app_id).await?)
    }

    /**
     * Reads a deployment's log from the requested byte offset.
     */
    pub async fn read_log(&self, id: Uuid, offset: u64) -> ApiResult<DeploymentLogChunk> {
        let deployment = self.get(id).await?;
        let chunk = self.logs.read_from(id, offset).await?;
        let done = matches!(
            deployment.status,
            DeploymentStatus::Succeeded | DeploymentStatus::Failed
        );

        Ok(DeploymentLogChunk {
            bytes: chunk.bytes,
            next_offset: chunk.next_offset,
            done,
        })
    }

    /**
     * Persists a queued deployment and its job, and marks its application
     * as deploying. The job keeps the application's status from before,
     * so it can be restored if the deployment fails harmlessly.
     *
     * # Errors
     *
     * Returns an error if the application does not exist
     * or the database operation fails.
     */
    async fn record_begin(&self, deployment: &Deployment) -> Result<(), AppError> {
        let app = self
            .db
            .apps()
            .get(deployment.app_id)
            .await?
            .ok_or(AppError::NotFound("app"))?;

        if !self.db.deployments().begin(deployment, app.status).await? {
            return Err(AppError::NotFound("app"));
        }

        Ok(())
    }
}
