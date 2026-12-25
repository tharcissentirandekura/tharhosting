/*!
 * Shared application context used by services, and HTTP request handlers.
 */

use std::sync::Arc;

use crate::config::Config;
use crate::db::Database;
use crate::services::{
    AppOperationCoordinator, AppService, Deployer, DeploymentService, JobService,
};
use crate::storage::{DataDir, DeployLogStore};
use crate::tools::{DockerClient, GitClient, GithubApp};
use crate::worker::JobWorker;

/**
 * Contains shared infrastructure and application services.
 */
#[derive(Clone)]
pub struct AppContext {
    pub apps: AppService,
    pub config: Arc<Config>,
    pub deployments: DeploymentService,
    pub jobs: JobService,
    db: Database,
    logs: DeployLogStore,
    /** Shared with the services, so the worker and API never touch one app at once. */
    coordinator: AppOperationCoordinator,
    /** Runs deployments; only the background worker uses it. */
    deployer: Deployer,
}

impl AppContext {
    /**
     * Initializes shared application dependencies. Without `github`, only
     * repositories that need no login can be deployed.
     */
    pub fn new(config: Config, db: Database, github: Option<GithubApp>) -> Self {
        let config = Arc::new(config);
        let coordinator = AppOperationCoordinator::new();
        let data = DataDir::new(config.data_dir.clone());
        let git = GitClient::new(config.git_bin.clone(), github.map(Arc::new));
        let docker = DockerClient::new(config.docker_bin.clone(), config.app_bind.clone());

        let apps = AppService::new(
            db.clone(),
            Arc::clone(&config),
            coordinator.clone(),
            data.logs(),
            data.checkouts(),
            docker.clone(),
        );

        let deployer = Deployer::new(git, docker, data.checkouts());
        let deployments = DeploymentService::new(db.clone(), coordinator.clone(), data.logs());

        Self {
            apps,
            config,
            deployments,
            jobs: JobService::new(db.clone()),
            db,
            logs: data.logs(),
            coordinator,
            deployer,
        }
    }

    /**
     * Builds the background job worker. It shares this context's coordinator
     * and deployer.
     */
    pub fn job_worker(&self) -> JobWorker {
        JobWorker::new(
            self.db.clone(),
            Arc::clone(&self.config),
            self.logs.clone(),
            self.deployer.clone(),
            self.coordinator.clone(),
        )
    }
}
