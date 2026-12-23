/*!
 * Deployment service: accepts deployments, and looks up their status,
 * history and logs. The `Deployer` does the actual deploying work.
 */

use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::db::database::Database;
use crate::db::model::{Deployment, DeploymentStatus, Trigger};
use crate::domain::app::AppStatus;
use crate::services::{Deployer, AppOperationCoordinator};
use crate::storage:: DeployLogStore;

/**
 * Manages the application deployment lifecycle
 */
#[derive(Clone)]
pub struct DeploymentService {
    db: Database,
    operations: AppOperationCoordinator,
    logs: DeployLogStore,
    deployer: Deployer,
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
     * Creates a deployment service with no active deployments.
     */
    pub fn new(
        db: Database,
        operations: AppOperationCoordinator,
        logs: DeployLogStore,
        deployer: Deployer
    ) -> Self {
        Self {
            db,
            operations,
            logs,
            deployer
        }
    }

    /**
     * Replaces the deployer, so the service and the background worker can
     * share one that is already configured (for example, with GitHub).
     */
    pub fn with_deployer(mut self, deployer: Deployer) -> Self {
        self.deployer = deployer;
        self
    }

    /**
     * Records a deployment and runs it in the background.
     *
     * The application is marked as deploying immediately.
     * Only one operation per application is allowed at a time.
     *
     * # Errors
     *
     * Returns an error if the application does not exist,
     * another operation is in progress, or persistence fails.
     */
    pub async fn deploy(&self, app_id: Uuid, trigger: Trigger) -> Result<Deployment, AppError> {
        let permit = self
            .operations
            .try_acquire(app_id)
            .ok_or_else(|| AppError::Conflict("another operation is in progress".into()))?;

        let deployment = Deployment::new(app_id, trigger);
        let previous_status = self.record_begin(&deployment).await?;

        let deployer = self.deployer.clone();
        let deployment_id = deployment.id;

        tokio::spawn(async move {
            let _permit = permit;
            //call deployer 
            deployer.run(app_id, deployment_id, previous_status).await.ok();
        });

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
     * Persists a queued deployment, marks its application as
     * deploying, and returns the application's status from before,
     * so it can be restored if the deployment fails harmlessly.
     *
     * # Errors
     *
     * Returns an error if the application does not exist
     * or the database operation fails.
     */
    async fn record_begin(&self, deployment: &Deployment) -> Result<AppStatus, AppError> {
        let app = self
            .db
            .apps()
            .get(deployment.app_id)
            .await?
            .ok_or(AppError::NotFound("app"))?;

        if !self.db.deployments().begin(deployment).await? {
            return Err(AppError::NotFound("app"));
        }

        Ok(app.status)
    }
}
