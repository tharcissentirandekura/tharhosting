/*!
 * Manages application registration, configuration,
 * and container lifecycle operations.
 */

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::api::error::{ApiResult, AppError};
use crate::config::Config;
use crate::db::database::Database;
use crate::domain::app::{App, AppPatch, AppStatus};
use crate::domain::validation::*;
use crate::services::{AppOperationCoordinator, OperationPermit};
use crate::storage::{DeployCheckoutStore, DeployLogStore};
use crate::tools::DockerClient;

/**
 * Input required to register an application.
 * Independent of the HTTP request format.
 */
pub struct NewApp {
    pub name: String,
    pub repo_url: String,
    pub branch: String,
    pub dockerfile: String,
    pub container_port: u16,
    pub env: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
enum RuntimeAction {
    Start,
    Stop,
}

/**
 * Manages applications and their runtime lifecycle.
 */
#[derive(Clone)]
pub struct AppService {
    db: Database,
    config: Arc<Config>,
    coordinator: AppOperationCoordinator,
    /** Deploy logs, deleted along with an app. */
    logs: DeployLogStore,
    /** Source checkouts, deleted along with an app. */
    checkouts: DeployCheckoutStore,
    docker: DockerClient,
    creating: Arc<Mutex<()>>,
}

impl AppService {
    /**
     * Creates the app service on top of the shared database, config,
     * operation coordinator, deploy stores and docker client.
     */
    pub fn new(
        db: Database,
        config: Arc<Config>,
        coordinator: AppOperationCoordinator,
        logs: DeployLogStore,
        checkouts: DeployCheckoutStore,
        docker: DockerClient,
    ) -> Self {
        Self {
            db,
            config,
            coordinator,
            logs,
            checkouts,
            docker,
            creating: Arc::new(Mutex::new(())),
        }
    }

    /**
     * Returns all registered applications.
     */
    pub async fn list(&self) -> ApiResult<Vec<App>> {
        let apps = self.db.apps();
        Ok(apps.list().await?)
    }

    /**
     * Returns applications configured to deploy from `branch`.
     */
    pub async fn list_on_branch(&self, branch: &str) -> ApiResult<Vec<App>> {
        Ok(self.db.apps().on_branch(branch).await?)
    }

    /**
     * Retrieves an application by its name or UUID.
     */
    pub async fn get(&self, key: &str) -> ApiResult<App> {
        let apps = self.db.apps();
        apps.find(key).await?.ok_or(AppError::NotFound("app"))
    }
    /**
     * Starts the application's existing container.
     */
    pub async fn start(&self, key: &str) -> ApiResult<App> {
        self.set_running(key, RuntimeAction::Start).await
    }

    /**
     * Stops the application's existing container.
     */
    pub async fn stop(&self, key: &str) -> ApiResult<App> {
        self.set_running(key, RuntimeAction::Stop).await
    }
    /**
     * Changes the runtime state of an application.
     */
    async fn set_running(&self, key: &str, action: RuntimeAction) -> ApiResult<App> {
        let (mut app, _permit) = self.acquire_app(key).await?;
        match action {
            RuntimeAction::Start => app.start()?,
            RuntimeAction::Stop => app.stop()?,
        }

        let result = match action {
            RuntimeAction::Start => self.docker.start(&app).await,
            RuntimeAction::Stop => self.docker.stop(&app).await,
        };

        result.map_err(|e| AppError::Internal(format!("docker: {e}")))?;

        self.db
            .apps()
            .set_status(app.id, app.status)
            .await?
            .ok_or(AppError::NotFound("app"))
    }
    /**
     * Validates and registers a new application
     */
    pub async fn create(&self, meta: NewApp) -> ApiResult<App> {
        validate_name(&meta.name)?;
        validate_repo_url(&meta.repo_url)?;
        validate_branch(&meta.branch)?;
        validate_dockerfile(&meta.dockerfile)?;
        validate_port(meta.container_port)?;
        validate_env(&meta.env)?;
        // acquire creating lock
        let _creating = self.creating.lock().await;
        let used = self.db.apps().used_host_ports().await?;
        let host_port = Self::next_free_port(&used, self.config.port_range_start)
            .ok_or_else(|| AppError::Internal("no free ports left".into()))?;

        let now = Utc::now();
        let app = App {
            id: Uuid::new_v4(),
            name: meta.name,
            repo_url: meta.repo_url,
            branch: meta.branch,
            dockerfile: meta.dockerfile,
            container_port: meta.container_port,
            host_port,
            env: meta.env,
            status: AppStatus::Created,
            current_deployment: None,
            created_at: now,
            updated_at: now,
        };
        self.db.apps().insert(&app).await?;
        // self.db.apps().insert(&app).await.map_err(|e| match e {
        //     DbError::Conflict(column) if column == "apps.name" => {
        //         AppError::Conflict(format!("app {:?} already exists", app.name))
        //     }
        //     other => other.into(),
        // })?;

        Ok(app)
    }

    /**
     * Updates an application's deployment configuration.
     *
     * Changes take effect during the next deployment.
     */
    pub async fn update(&self, key: &str, patch: AppPatch) -> ApiResult<App> {
        if let Some(url) = &patch.repo_url {
            validate_repo_url(url)?;
        }

        if let Some(branch) = &patch.branch {
            validate_branch(branch)?;
        }

        if let Some(file) = &patch.dockerfile {
            validate_dockerfile(file)?;
        }

        if let Some(port) = patch.container_port {
            validate_port(port)?;
        }

        if let Some(env) = &patch.env {
            validate_env(env)?;
        }

        let (app, _permit) = self.acquire_app(key).await?;
        self.db
            .apps()
            .update(app.id, patch)
            .await?
            .ok_or(AppError::NotFound("app"))
    }

    /**
     * Removes an application's runtime resources,
     * deployment history, and database record.
     */
    pub async fn delete(&self, key: &str) -> ApiResult<()> {
        let (app, _permit) = self.acquire_app(key).await?;
        // check if app was deployed first, otherwise skip docker operation
        // app that was never deployed has neither container nor images
        if !matches!(app.status, AppStatus::Created) {
            self.docker.remove_container(&app).await?;
            self.docker.remove_images(&app).await;
        }

        self.checkouts.remove(app.id).await;

        let deployments = self.db.apps().delete(app.id).await?;

        for id in deployments {
            self.logs.remove(id).await;
        }

        log::info!("deleted app {}", app.name);

        Ok(())
    }

    /**
     * Observes the application's current container state.
     */
    pub async fn container_state(&self, app: &App) -> Option<String> {
        self.docker.container_state(app).await
    }

    /**
     * Acquires exclusive access to an existing application
     * and retrieves its current database record.
     */
    async fn acquire_app(&self, key: &str) -> ApiResult<(App, OperationPermit)> {
        let app = self.get(key).await?;
        let permit = self
            .coordinator
            .try_acquire(app.id)
            .ok_or_else(|| AppError::Conflict("another operation is in progress".into()))?;
        // Refresh the record after acquiring the permit in case it changed during lookup.
        let app = self
            .db
            .apps()
            .get(app.id)
            .await?
            .ok_or(AppError::NotFound("app"))?;

        Ok((app, permit))
    }
    /** Finds an available host port, preserving the existing allocation policy. */
    fn next_free_port(used: &HashSet<u16>, start: u16) -> Option<u16> {
        (start..=u16::MAX).find(|port| {
            !used.contains(port) && std::net::TcpListener::bind(("0.0.0.0", *port)).is_ok()
        })
    }
}
