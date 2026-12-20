/*!
 * Application state and lifecycle rules.
 */

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/**
 * Where an app is in its lifecycle.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppStatus {
    Created,
    Deploying,
    Running,
    Stopped,
    Failed,
}

/**
 * An application tharhosting builds from a git repository and runs in a container.
 */
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub id: Uuid,
    /** DNS-ish slug, unique; used for the container and image names. */
    pub name: String,
    pub repo_url: String,
    pub branch: String,
    /** Path of the Dockerfile inside the repo, relative to the repo root. */
    pub dockerfile: String,
    /** Port the app listens on inside its container. */
    pub container_port: u16,
    /** Port on the host that forwards to `container_port`. */
    pub host_port: u16,
    pub env: BTreeMap<String, String>,
    pub status: AppStatus,
    pub current_deployment: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/**
 * Fields of an app that may be changed after creation. `None` keeps the
 * current value.
 */
#[derive(Debug, Default)]
pub struct AppPatch {
    pub repo_url: Option<String>,
    pub branch: Option<String>,
    pub dockerfile: Option<String>,
    pub container_port: Option<u16>,
    pub env: Option<BTreeMap<String, String>>,
}

/**
 * An operation violates a rule of the application itself.
 */
#[derive(Debug, PartialEq, Eq)]
pub enum DomainError {
    NeverDeployed,
    InvalidTransition {
        operation: &'static str,
        status: AppStatus,
    },
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DomainError::NeverDeployed => f.write_str("app has never been deployed"),
            DomainError::InvalidTransition { operation, status } => {
                write!(f, "cannot {operation} app while status is {status:?}")
            }
        }
    }
}

impl std::error::Error for DomainError {}

impl App {
    /**
     * Returns the default Dockerfile path when an app doesn't specify one.
     */
    pub fn default_dockerfile() -> String {
        "Dockerfile".into()
    }

    /** Name of the app's docker container: `th-<name>`. */
    pub fn container_name(&self) -> String {
        format!("th-{}", self.name)
    }

    /** Docker image repository for the app: `tharhosting/<name>`. */
    pub fn image_repo(&self) -> String {
        format!("tharhosting/{}", self.name)
    }

    /** Applies the domain transition for starting a previously deployed app. */
    pub fn start(&mut self) -> Result<(), DomainError> {
        if self.current_deployment.is_none() {
            return Err(DomainError::NeverDeployed);
        }

        if !matches!(self.status, AppStatus::Stopped | AppStatus::Failed) {
            return Err(DomainError::InvalidTransition {
                operation: "start",
                status: self.status,
            });
        }

        self.status = AppStatus::Running;
        self.updated_at = Utc::now();
        Ok(())
    }

    /** Applies the domain transition for stopping a running app. */
    pub fn stop(&mut self) -> Result<(), DomainError> {
        if self.current_deployment.is_none() {
            return Err(DomainError::NeverDeployed);
        }

        if self.status != AppStatus::Running {
            return Err(DomainError::InvalidTransition {
                operation: "stop",
                status: self.status,
            });
        }

        self.status = AppStatus::Stopped;
        self.updated_at = Utc::now();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(status: AppStatus, deployed: bool) -> App {
        let now = Utc::now();
        App {
            id: Uuid::new_v4(),
            name: "test-app".into(),
            repo_url: "https://example.com/test/app".into(),
            branch: "main".into(),
            dockerfile: App::default_dockerfile(),
            container_port: 8080,
            host_port: 8000,
            env: BTreeMap::new(),
            status,
            current_deployment: deployed.then(Uuid::new_v4),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn start_and_stop_apply_lifecycle_transitions() {
        let mut app = app(AppStatus::Stopped, true);

        app.start().unwrap();
        assert_eq!(app.status, AppStatus::Running);

        app.stop().unwrap();
        assert_eq!(app.status, AppStatus::Stopped);
    }

    #[test]
    fn lifecycle_operations_reject_invalid_states() {
        let mut never_deployed = app(AppStatus::Created, false);
        assert_eq!(never_deployed.start(), Err(DomainError::NeverDeployed));

        let mut already_running = app(AppStatus::Running, true);
        assert!(matches!(
            already_running.start(),
            Err(DomainError::InvalidTransition { .. })
        ));
    }
}
