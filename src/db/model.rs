/*!
 * The data model: apps and their deployments, as stored in the `apps` and
 * `deployments` tables and returned by the API.
 */

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/**
 * Where an app is in its lifecycle.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum AppStatus {
    /** Registered, never deployed. */
    Created,
    Deploying,
    Running,
    Stopped,
    Failed,
}

/**
 * Progress of a single deployment attempt.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum DeploymentStatus {
    Queued,
    Building,
    Succeeded,
    Failed,
}

/**
 * What started a deployment.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Trigger {
    /** Requested through the API. */
    Manual,
    /** Started by a GitHub push event. */
    Webhook,
}

/**
 * The Dockerfile used when an app doesn't name one: `Dockerfile` at the
 * repository root. The API's create request defaults to it, and so does the
 * `dockerfile` column.
 */
pub fn default_dockerfile() -> String {
    "Dockerfile".into()
}

/**
 * An application tharhosting builds from a git repository and runs in a container.
 */
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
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
    #[sqlx(json)]
    pub env: BTreeMap<String, String>,
    pub status: AppStatus,
    pub current_deployment: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl App {
    /** Name of the app's docker container: `th-<name>`. */
    pub fn container_name(&self) -> String {
        format!("th-{}", self.name)
    }

    /** Docker image repository for the app: `tharhosting/<name>`. */
    pub fn image_repo(&self) -> String {
        format!("tharhosting/{}", self.name)
    }
}

/**
 * One attempt to build and run an app.
 */
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Deployment {
    pub id: Uuid,
    pub app_id: Uuid,
    pub status: DeploymentStatus,
    pub trigger: Trigger,
    /** Commit SHA that was built, once known. */
    pub commit: Option<String>,
    pub image: Option<String>,
    /** Why the deployment failed, if it did. */
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl Deployment {
    /** Creates a queued deployment for `app_id` with a fresh id. */
    pub fn new(app_id: Uuid, trigger: Trigger) -> Self {
        Deployment {
            id: Uuid::new_v4(),
            app_id,
            status: DeploymentStatus::Queued,
            trigger,
            commit: None,
            image: None,
            error: None,
            created_at: Utc::now(),
            finished_at: None,
        }
    }
}


#[derive(Deserialize)]
pub struct RollbackBody {
    pub target_deployment_id: Option<String>,
}