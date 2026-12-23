/*!
 * The objective of this file is running the dploy steps
 * clone repo -> build -> containerize with docker -> publish
 *
 * The code should be the same as that in deployment service
 */
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::config::Config;
use crate::db::database::Database;
use crate::domain::app::AppStatus;
use crate::domain::repository::normalize_repo_url;
use crate::storage::{DeployCheckoutStore, DeployLogStore, DeployLogging, resolve_inside};
use crate::tools::github_app::GithubApp;
use crate::tools::{docker, git};

#[derive(Clone)]
pub struct Deployer {
    db: Database,
    config: Arc<Config>,
    logs: DeployLogStore,
    checkouts: DeployCheckoutStore,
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

impl Deployer {
    pub fn new(
        db: Database,
        config: Arc<Config>,
        logs: DeployLogStore,
        checkouts: DeployCheckoutStore,
    ) -> Self {
        Self {
            db,
            config,
            logs,
            checkouts,
            github: None,
        }
    }

    /**
     * Configures optional GitHub App authentication for deployer
     */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.github = github.map(Arc::new);
        self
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
     *
     * Nothing runs, and nothing is saved, unless the deployment is still
     * queued: one that already succeeded or failed is left as it is.
     *
     * # Errors
     *
     * Returns the failure message if the deployment failed, wasn't queued, or
     * its outcome could not be saved. The message is for the caller's own
     * bookkeeping, such as a job record.
     */
    pub async fn run(
        &self,
        app_id: Uuid,
        deployment_id: Uuid,
        previous_status: AppStatus,
    ) -> Result<(), String> {
        match self.db.deployments().mark_building(deployment_id).await {
            Ok(true) => {}
            Ok(false) => {
                log::warn!("deployment {deployment_id} is no longer queued; not running it");
                return Err("deployment is no longer queued".to_string());
            }
            Err(e) => {
                log::error!("could not mark deployment {deployment_id} as building: {e}");
                return Err(format!("could not mark deployment as building: {e}"));
            }
        }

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

        let (persisted, outcome) = match result {
            Ok(release) => {
                log::info!("deployment {deployment_id} succeeded");

                let persisted = self
                    .db
                    .deployments()
                    .mark_succeeded(deployment_id, app_id, release.commit, release.image)
                    .await;

                (persisted, Ok(()))
            }

            Err(failure) => {
                log::warn!("deployment {deployment_id} failed: {}", failure.message);

                let app_status = match (failure.container_replaced, previous_status) {
                    (false, AppStatus::Running | AppStatus::Stopped) => previous_status,

                    _ => AppStatus::Failed,
                };

                let persisted = self
                    .db
                    .deployments()
                    .mark_failed(deployment_id, app_id, &failure.message, app_status)
                    .await;

                (persisted, Err(failure.message))
            }
        };

        if let Err(e) = persisted {
            log::error!("could not persist result of deployment {deployment_id}: {e}");
            return Err(format!("could not save deployment result: {e}"));
        }

        outcome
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

        let checkout_dir = self.checkouts.prepare(app.id).await?;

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

        // The Dockerfile must be a real file inside the checkout, not a path
        // or symlink pointing elsewhere on the host.
        if resolve_inside(&checkout_dir, &app.dockerfile).is_none() {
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
