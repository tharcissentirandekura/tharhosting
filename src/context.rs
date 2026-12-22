/*!
 * Shared application state used by HTTP request handlers.
 */

use std::sync::Arc;

use crate::config::Config;
use crate::db::database::Database;
use crate::logging::DeployLogStore;
use crate::services::apps::AppService;
use crate::services::coordinator::AppOperationCoordinator;
use crate::services::deployments::DeploymentService;
use crate::tools::github_app::GithubApp;

/**
 * Contains shared infrastructure and application services.
 */
#[derive(Clone)]
pub struct AppContext {
    pub apps: AppService,
    pub config: Arc<Config>,
    pub deployments: DeploymentService,
}

impl AppContext {
    /**
     * Initializes shared application dependencies.
     */
    pub fn new(config: Config, db: Database) -> Self {
        let config = Arc::new(config);
        let coordinator = AppOperationCoordinator::new();
        let logs = DeployLogStore::in_data_dir(&config.data_dir);

        let apps = AppService::new(
            db.clone(),
            Arc::clone(&config),
            coordinator.clone(),
            logs.clone(),
        );
        let deployments =
            DeploymentService::new(db.clone(), Arc::clone(&config), coordinator, logs);

        Self {
            apps,
            config,
            deployments,
        }
    }

    /**
     * Configures GitHub App authentication.
     */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.deployments = self.deployments.with_github(github);
        self
    }
}
