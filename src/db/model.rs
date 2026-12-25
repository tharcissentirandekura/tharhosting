/*!
 * SQL row types and persisted deployment models for the `apps` and
 * `deployments` tables.
 */

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::app::{App, AppStatus};

/**
 * Database representation of an app lifecycle status.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum DbAppStatus {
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

impl From<AppStatus> for DbAppStatus {
    fn from(status: AppStatus) -> Self {
        match status {
            AppStatus::Created => Self::Created,
            AppStatus::Deploying => Self::Deploying,
            AppStatus::Running => Self::Running,
            AppStatus::Stopped => Self::Stopped,
            AppStatus::Failed => Self::Failed,
        }
    }
}

impl From<DbAppStatus> for AppStatus {
    fn from(status: DbAppStatus) -> Self {
        match status {
            DbAppStatus::Created => Self::Created,
            DbAppStatus::Deploying => Self::Deploying,
            DbAppStatus::Running => Self::Running,
            DbAppStatus::Stopped => Self::Stopped,
            DbAppStatus::Failed => Self::Failed,
        }
    }
}

/**
 * SQL row shape for an app. Domain types are kept free of SQLx derives.
 */
#[derive(Debug, sqlx::FromRow)]
pub struct AppRow {
    pub id: Uuid,
    pub name: String,
    pub repo_url: String,
    pub branch: String,
    pub dockerfile: String,
    pub container_port: u16,
    pub host_port: u16,
    #[sqlx(json)]
    pub env: BTreeMap<String, String>,
    pub status: DbAppStatus,
    pub current_deployment: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<AppRow> for App {
    fn from(row: AppRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            repo_url: row.repo_url,
            branch: row.branch,
            dockerfile: row.dockerfile,
            container_port: row.container_port,
            host_port: row.host_port,
            env: row.env,
            status: row.status.into(),
            current_deployment: row.current_deployment,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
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
