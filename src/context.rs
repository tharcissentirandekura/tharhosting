/*!
 * Shared application context used by services, and HTTP request handlers.
 */

use std::sync::Arc;

use crate::config::Config;
use crate::db::Database;
use crate::services::{AppOperationCoordinator, AppService, Deployer, DeploymentService};
use crate::storage::DataDir;
use crate::tools::GithubApp;
use crate::worker::JobWorker;

/**
 * Contains shared infrastructure and application services.
 */
#[derive(Clone)]
pub struct AppContext {
    pub apps: AppService,
    pub config: Arc<Config>,
    pub deployments: DeploymentService,
    db: Database,
    /** Shared with the services, so the worker and API never touch one app at once. */
    coordinator: AppOperationCoordinator,
    /** Shared with `deployments`, so both use the same GitHub configuration. */
    deployer: Deployer,
}

impl AppContext {
    /**
     * Initializes shared application dependencies.
     */
    pub fn new(config: Config, db: Database) -> Self {
        let config = Arc::new(config);
        let coordinator = AppOperationCoordinator::new();
        let data = DataDir::new(config.data_dir.clone());

        let apps = AppService::new(
            db.clone(),
            Arc::clone(&config),
            coordinator.clone(),
            data.logs(),
            data.checkouts(),
        );

        let deployer = Deployer::new(
            db.clone(),
            Arc::clone(&config),
            data.logs(),
            data.checkouts(),
        );
        let deployments = DeploymentService::new(
            db.clone(),
            coordinator.clone(),
            data.logs(),
            deployer.clone(),
        );

        Self {
            apps,
            config,
            deployments,
            db,
            coordinator,
            deployer,
        }
    }

    /**
     * Configures GitHub App authentication.
     */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.deployer = self.deployer.with_github(github);
        self.deployments = self.deployments.with_deployer(self.deployer.clone());
        self
    }

    /**
     * Builds the background job worker. It shares this context's coordinator
     * and deployer, so call it after `with_github`.
     */
    pub fn job_worker(&self) -> JobWorker {
        JobWorker::new(
            self.db.jobs(),
            self.deployer.clone(),
            self.coordinator.clone(),
        )
    }
}
