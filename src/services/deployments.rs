/*!
 * Deployment service: clones repositories, builds Docker images,
 * and replaces running containers.
 */

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::config::Config;
use crate::db::database::Database;
use crate::db::model::{Deployment, DeploymentStatus, Trigger};
use crate::domain::app::AppStatus;
use crate::domain::repository::normalize_repo_url;
use crate::services::coordinator::AppOperationCoordinator;
use crate::tools::github_app::GithubApp;
use crate::tools::process::log_line;
use crate::tools::{docker, git};

/**
 * Manages the application deployment lifecycle
 */
#[derive(Clone)]
pub struct DeploymentService {
    db: Database,
    config: Arc<Config>,
    operations: AppOperationCoordinator,
    /** Optional GitHub App authentication client. */
    github: Option<Arc<GithubApp>>,
}

/**
 * Represents a deployment failure and whether the previous
 * container was affected.
 */
struct Failure {
    msg: String,

    /** Whether the previous container replacement was attempted. */
    replaced: bool,
}

/**
 * A chunk of deployment output and the offset to use for the next read.
 */
pub struct DeploymentLogs {
    pub bytes: Vec<u8>,
    pub next_offset: u64,
    pub done: bool,
}

/**
 * Converts errors occurring before container replacement
 * into deployment failures.
 */
impl From<String> for Failure {
    fn from(msg: String) -> Self {
        Self {
            msg,
            replaced: false,
        }
    }
}

impl DeploymentService {
    /**
     * Creates a deployment service with no active deployments.
     */
    pub fn new(db: Database, config: Arc<Config>, operations: AppOperationCoordinator) -> Self {
        Self {
            db,
            config,
            operations,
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
     * Returns whether an application currently has a deployment
     * in progress.
     */
    pub fn is_deploying(&self, app_id: Uuid) -> bool {
        self.is_busy(app_id)
    }

    /**
     * Checks whether a mutating operation is active on an application.
     */
    pub fn is_busy(&self, app_id: Uuid) -> bool {
        self.operations.is_busy(app_id)
    }

    /**
     * Records a deployment and executes it in the background.
     *
     * The application is marked as deploying immediately.
     * Only one deployment per application is allowed at a time.
     *
     * # Errors
     *
     * Returns an error if the application does not exist,
     * a deployment is already running, or persistence fails.
     */
    pub async fn start(&self, app_id: Uuid, trigger: Trigger) -> Result<Deployment, AppError> {
        let permit = self
            .operations
            .try_acquire(app_id)
            .ok_or_else(|| AppError::Conflict("another operation is in progress".into()))?;

        let dep = Deployment::new(app_id, trigger);
        let prev = self.record_start(&dep).await?;

        let service = self.clone();
        let dep_id = dep.id;

        tokio::spawn(async move {
            let _permit = permit;
            service.run(app_id, dep_id, prev).await;
        });

        Ok(dep)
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
     * Reads deployment output from the requested byte offset.
     */
    pub async fn read_logs(&self, id: Uuid, offset: u64) -> ApiResult<DeploymentLogs> {
        let deployment = self.get(id).await?;
        let bytes = match tokio::fs::read(self.log_path(id)).await {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };

        let next_offset = bytes.len() as u64;
        let start = offset.min(next_offset) as usize;
        let done = matches!(
            deployment.status,
            DeploymentStatus::Succeeded | DeploymentStatus::Failed
        );

        Ok(DeploymentLogs {
            bytes: bytes[start..].to_vec(),
            next_offset,
            done,
        })
    }

    /**
     * Persists a queued deployment, marks its application as
     * deploying, and returns the previous application status.
     *
     * # Errors
     *
     * Returns an error if the application does not exist
     * or the database operation fails.
     */
    async fn record_start(&self, dep: &Deployment) -> Result<AppStatus, AppError> {
        let app = self
            .db
            .apps()
            .get(dep.app_id)
            .await?
            .ok_or(AppError::NotFound("app"))?;

        if !self.db.deployments().begin(dep).await? {
            return Err(AppError::NotFound("app"));
        }

        Ok(app.status)
    }

    /**
     * Returns the filesystem path of a deployment's log file.
     */
    pub fn log_path(&self, dep_id: Uuid) -> PathBuf {
        self.config.logs_dir().join(format!("{dep_id}.log"))
    }

    /**
     * Executes a deployment pipeline and persists its outcome.
     *
     * On success, the deployment is marked as succeeded.
     * On failure, the previous application status is restored
     * when the running container has not been replaced.
     */
    async fn run(&self, app_id: Uuid, dep_id: Uuid, prev: AppStatus) {
        let log = self.log_path(dep_id);

        let _ = std::fs::create_dir_all(self.config.logs_dir());

        let result = self.pipeline(app_id, dep_id, &log).await;

        let saved = match result {
            Ok((commit, image)) => {
                log_line(&log, "==> deploy succeeded");
                log::info!("deployment {dep_id} succeeded");

                self.db
                    .deployments()
                    .succeed(dep_id, app_id, commit, image)
                    .await
            }

            Err(f) => {
                log_line(&log, &format!("==> deploy failed: {}", f.msg));

                log::warn!("deployment {dep_id} failed: {}", f.msg);

                let app_status = match (f.replaced, prev) {
                    (false, AppStatus::Running | AppStatus::Stopped) => prev,

                    _ => AppStatus::Failed,
                };

                self.db
                    .deployments()
                    .fail(dep_id, app_id, &f.msg, app_status)
                    .await
            }
        };

        if let Err(e) = saved {
            log::error!("could not persist result of deployment {dep_id}: {e}");
        }
    }

    /**
     * Executes the deployment pipeline.
     *
     * Clones the repository, validates the Dockerfile,
     * builds the image, and replaces the running container.
     *
     * Returns the commit SHA and image tag on success.
     *
     * # Errors
     *
     * Returns a deployment failure describing the first
     * unsuccessful pipeline step.
     */
    async fn pipeline(
        &self,
        app_id: Uuid,
        dep_id: Uuid,
        log: &Path,
    ) -> Result<(Option<String>, String), Failure> {
        let configuration = &self.config;

        self.db
            .deployments()
            .mark_building(dep_id)
            .await
            .map_err(|e| e.to_string())?;

        let app = self
            .db
            .apps()
            .get(app_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "app was deleted".to_string())?;

        log_line(
            log,
            &format!(
                "==> deploying {} from {} ({}) at {}",
                app.name,
                app.repo_url,
                app.branch,
                Utc::now().to_rfc3339()
            ),
        );

        let src = configuration.builds_dir().join(app.id.to_string());

        if src.exists() {
            tokio::fs::remove_dir_all(&src)
                .await
                .map_err(|e| format!("cannot clear build dir: {e}"))?;
        }

        tokio::fs::create_dir_all(configuration.builds_dir())
            .await
            .map_err(|e| format!("cannot create build dir: {e}"))?;

        let token = match &self.github {
            Some(gh) => gh.token_for_repo(&app.repo_url).await?,
            None => None,
        };

        // Authentication requires an HTTPS repository URL.
        let url = match &token {
            Some(_) => {
                log_line(log, "==> authenticating as the GitHub App");

                format!("https://{}.git", normalize_repo_url(&app.repo_url))
            }

            None => app.repo_url.clone(),
        };

        git::clone(
            &configuration.git_bin,
            &url,
            &app.branch,
            &src,
            log,
            token.as_deref(),
        )
        .await?;

        let commit = git::head_commit(&configuration.git_bin, &src).await.ok();

        if let Some(c) = &commit {
            log_line(log, &format!("==> commit {c}"));
        }

        // Ensure the Dockerfile resolves inside the checkout.
        let dockerfile = src.join(&app.dockerfile);

        let inside_repo = match (dockerfile.canonicalize(), src.canonicalize()) {
            (Ok(file), Ok(root)) => file.is_file() && file.starts_with(root),

            _ => false,
        };

        if !inside_repo {
            return Err(format!("no {} in the repository", app.dockerfile).into());
        }

        let tag = &dep_id.simple().to_string()[..12];
        let image = format!("{}:{tag}", app.image_repo());

        docker::build(&configuration.docker_bin, &app, &image, &src, log).await?;

        log_line(log, "==> starting container");

        docker::replace_container(
            &configuration.docker_bin,
            &app,
            &image,
            &configuration.app_bind,
            log,
        )
        .await
        .map_err(|msg| Failure {
            msg,
            replaced: true,
        })?;

        log_line(
            log,
            &format!(
                "==> live at http://{}:{}",
                configuration.public_host, app.host_port
            ),
        );

        Ok((commit, image))
    }
}
