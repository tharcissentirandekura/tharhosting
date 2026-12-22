/*!
 * Deployment service: clones repositories, builds Docker images,
 * and replaces running containers.
 */

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::config::Config;
use crate::db::database::Database;
use crate::db::model::{Deployment, DeploymentStatus, Trigger};
use crate::domain::app::AppStatus;
use crate::domain::repository::normalize_repo_url;
use crate::logging::{DeployLogStore, DeployLogging};
use crate::services::coordinator::AppOperationCoordinator;
use crate::tools::github_app::GithubApp;
use crate::tools::{docker, git};

/**
 * Manages the application deployment lifecycle
 */
#[derive(Clone)]
pub struct DeploymentService {
    db: Database,
    config: Arc<Config>,
    operations: AppOperationCoordinator,
    /** Where each deployment's log file is written and read. */
    logs: DeployLogStore,
    /** Optional GitHub App authentication client. */
    github: Option<Arc<GithubApp>>,
}

/**
 * What a successful deployment produced.
 */
struct Release {
    /** The deployed commit SHA, if it could be read from the checkout. */
    commit: Option<String>,
    /** The image tag now running, e.g. `th-myapp:0123456789ab`. */
    image: String,
}

/**
 * Why a deployment failed, and whether the previous container was affected.
 */
struct DeployFailure {
    message: String,

    /**
     * Whether replacing the previous container was attempted. If not, the
     * previous version is still serving and the app keeps its old status.
     */
    container_replaced: bool,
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

/**
 * Converts errors occurring before container replacement
 * into deployment failures.
 */
impl From<String> for DeployFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            container_replaced: false,
        }
    }
}

impl DeploymentService {
    /**
     * Creates a deployment service with no active deployments.
     */
    pub fn new(
        db: Database,
        config: Arc<Config>,
        operations: AppOperationCoordinator,
        logs: DeployLogStore,
    ) -> Self {
        Self {
            db,
            config,
            operations,
            logs,
            github: None,
        }
    }

    /**
     * Configures optional GitHub App authentication.
     */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.github = github.map(Arc::new);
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

        let service = self.clone();
        let deployment_id = deployment.id;

        tokio::spawn(async move {
            let _permit = permit;
            service.run(app_id, deployment_id, previous_status).await;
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

    /**
     * Runs a deployment to completion and persists its outcome.
     *
     * On success, the deployment is marked as succeeded.
     * On failure, the previous application status is restored
     * when the running container has not been replaced.
     *
     * If the deploy log can't be opened, the deployment fails before any step
     * runs: a deploy whose output nobody can read is impossible to debug.
     */
    async fn run(&self, app_id: Uuid, deployment_id: Uuid, previous_status: AppStatus) {
        let result = match self.logs.open(deployment_id) {
            Ok(log) => {
                let result = self.run_steps(app_id, deployment_id, &log).await;
                match &result {
                    Ok(_) => log.write_line("==> deploy succeeded"),
                    Err(failure) => {
                        log.write_line(&format!("==> deploy failed: {}", failure.message))
                    }
                }
                result
            }
            Err(e) => Err(format!("cannot open deploy log: {e}").into()),
        };

        let persisted = match result {
            Ok(release) => {
                log::info!("deployment {deployment_id} succeeded");

                self.db
                    .deployments()
                    .mark_succeeded(deployment_id, app_id, release.commit, release.image)
                    .await
            }

            Err(failure) => {
                log::warn!("deployment {deployment_id} failed: {}", failure.message);

                let app_status = match (failure.container_replaced, previous_status) {
                    (false, AppStatus::Running | AppStatus::Stopped) => previous_status,

                    _ => AppStatus::Failed,
                };

                self.db
                    .deployments()
                    .mark_failed(deployment_id, app_id, &failure.message, app_status)
                    .await
            }
        };

        if let Err(e) = persisted {
            log::error!("could not persist result of deployment {deployment_id}: {e}");
        }
    }

    /**
     * Runs the steps of a deployment.
     *
     * Clones the repository, validates the Dockerfile,
     * builds the image, and replaces the running container.
     *
     * # Errors
     *
     * Returns a deployment failure describing the first
     * unsuccessful step.
     */
    async fn run_steps(
        &self,
        app_id: Uuid,
        deployment_id: Uuid,
        log: &DeployLogging,
    ) -> Result<Release, DeployFailure> {
        let config = &self.config;

        self.db
            .deployments()
            .mark_building(deployment_id)
            .await
            .map_err(|e| e.to_string())?;

        let app = self
            .db
            .apps()
            .get(app_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "app was deleted".to_string())?;

        log.write_line(&format!(
            "==> deploying {} from {} ({}) at {}",
            app.name,
            app.repo_url,
            app.branch,
            Utc::now().to_rfc3339()
        ));

        let checkout_dir = config.builds_dir().join(app.id.to_string());

        if checkout_dir.exists() {
            tokio::fs::remove_dir_all(&checkout_dir)
                .await
                .map_err(|e| format!("cannot clear build dir: {e}"))?;
        }

        tokio::fs::create_dir_all(config.builds_dir())
            .await
            .map_err(|e| format!("cannot create build dir: {e}"))?;

        let token = match &self.github {
            Some(github) => github.token_for_repo(&app.repo_url).await?,
            None => None,
        };

        // Authentication requires an HTTPS repository URL.
        let clone_url = match &token {
            Some(_) => {
                log.write_line("==> authenticating as the GitHub App");

                format!("https://{}.git", normalize_repo_url(&app.repo_url))
            }

            None => app.repo_url.clone(),
        };

        git::clone(
            &config.git_bin,
            &clone_url,
            &app.branch,
            &checkout_dir,
            log,
            token.as_deref(),
        )
        .await?;

        let commit = git::head_commit(&config.git_bin, &checkout_dir).await.ok();

        if let Some(commit) = &commit {
            log.write_line(&format!("==> commit {commit}"));
        }

        // Ensure the Dockerfile resolves inside the checkout.
        let dockerfile = checkout_dir.join(&app.dockerfile);

        let dockerfile_in_checkout = match (dockerfile.canonicalize(), checkout_dir.canonicalize())
        {
            (Ok(file), Ok(root)) => file.is_file() && file.starts_with(root),

            _ => false,
        };

        if !dockerfile_in_checkout {
            return Err(format!("no {} in the repository", app.dockerfile).into());
        }

        let tag = &deployment_id.simple().to_string()[..12];
        let image = format!("{}:{tag}", app.image_repo());

        docker::build(&config.docker_bin, &app, &image, &checkout_dir, log).await?;

        log.write_line("==> starting container");

        docker::replace_container(&config.docker_bin, &app, &image, &config.app_bind, log)
            .await
            .map_err(|message| DeployFailure {
                message,
                container_replaced: true,
            })?;

        log.write_line(&format!(
            "==> live at http://{}:{}",
            config.public_host, app.host_port
        ));

        Ok(Release { commit, image })
    }
}
