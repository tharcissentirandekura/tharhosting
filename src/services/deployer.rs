/*!
 * Runs the steps of a deployment: clones the repository, builds the image,
 * and replaces the running container. Saving the result is up to the caller.
 */
use std::fmt::Display;

use chrono::Utc;
use uuid::Uuid;

use crate::domain::app::App;
use crate::domain::repository::redact_credentials;
use crate::storage::{DeployCheckoutStore, DeployLogging, resolve_inside};
use crate::tools::{DockerClient, DockerError, GitClient, GitError};

/**
 * Turns an app's repository into a running container. It doesn't use the
 * database: the worker calls it and saves the result.
 */
#[derive(Clone)]
pub struct Deployer {
    git: GitClient,
    docker: DockerClient,
    checkouts: DeployCheckoutStore,
}

/**
 * What a successful deployment produced.
 */
pub struct Release {
    /** The deployed commit SHA, if it could be read from the checkout. */
    pub commit: Option<String>,
    /** The image tag now running, e.g. `tharhosting/myapp:0123456789ab`. */
    pub image: String,
}

/**
 * Why a deployment failed, and whether the previous container was affected.
 */
pub struct DeployFailure {
    pub message: String,

    /**
     * Whether replacing the previous container was attempted. If not, the
     * previous version is still serving and the app keeps its old status.
     */
    pub container_replaced: bool,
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

/**
 * Git only runs before container replacement, so the previous
 * version is still serving when it fails.
 */
impl From<GitError> for DeployFailure {
    fn from(error: GitError) -> Self {
        with_hint(&error, error.hint()).into()
    }
}

impl DeployFailure {
    /**
     * A docker failure. There is no `From<DockerError>`, because each step has
     * to say whether replacing the container had been attempted.
     */
    fn from_docker(error: DockerError, container_replaced: bool) -> Self {
        Self {
            message: with_hint(&error, error.hint()),
            container_replaced,
        }
    }
}

/** An error message followed by what the user can do about it, if anything. */
fn with_hint(error: &impl Display, hint: Option<&str>) -> String {
    match hint {
        Some(hint) => format!("{error}. {hint}"),
        None => error.to_string(),
    }
}

impl Deployer {
    pub fn new(git: GitClient, docker: DockerClient, checkouts: DeployCheckoutStore) -> Self {
        Self {
            git,
            docker,
            checkouts,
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
    pub async fn run(
        &self,
        app: &App,
        deployment_id: Uuid,
        log: &DeployLogging,
    ) -> Result<Release, DeployFailure> {
        log.write_line(&format!(
            "==> deploying {} from {} ({}) at {}",
            app.name,
            redact_credentials(&app.repo_url, &app.repo_url),
            app.branch,
            Utc::now().to_rfc3339()
        ));

        let checkout_dir = self.checkouts.prepare(app.id).await?;

        log.write_line("==> getting the code from github");

        let commit = self
            .git
            .fetch(&app.repo_url, &app.branch, &checkout_dir)
            .await?;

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

        self.docker
            .build(app, &image, &checkout_dir, log)
            .await
            .map_err(|e| DeployFailure::from_docker(e, false))?;

        log.write_line("==> starting container");

        self.docker
            .replace_container(app, &image, log)
            .await
            .map_err(|e| DeployFailure::from_docker(e, true))?;

        Ok(Release { commit, image })
    }
}
