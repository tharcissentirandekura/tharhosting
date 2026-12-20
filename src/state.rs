/*!
 * Shared application state used by HTTP request handlers.
 */

use std::sync::Arc;

use uuid::Uuid;

use crate::config::Config;
use crate::db::database::Database;
use crate::deploy::DeploymentService;
use crate::tools::github_app::GithubApp;

/**
 * Contains shared infrastructure and application services.
 */
#[derive(Clone)]
pub struct AppContext {
    pub db: Database,
    pub config: Arc<Config>,
    pub deployment: DeploymentService,
}

impl AppContext {
    /**
     * Initializes shared application dependencies.
     */
    pub fn new(config: Config, db: Database) -> Self {
        let config = Arc::new(config);

        let deployment = DeploymentService::new(db.clone(), Arc::clone(&config));

        Self {
            db,
            config,
            deployment,
        }
    }

    /**
     * Configures GitHub App authentication.
     */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.deployment = self.deployment.with_github(github);
        self
    }

    /**
     * Returns whether an application is being deployed.
     */
    pub fn is_deploying(&self, app_id: Uuid) -> bool {
        self.deployment.is_deploying(app_id)
    }
}
