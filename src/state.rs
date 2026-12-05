/*!
 * The shared application state passed to request handlers and deploy tasks.
 */

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::config::Config;
use crate::db::database::Database;
use crate::tools::github_app::GithubApp;

/**
 * Shared state handed to every request handler and deploy task.
 *
 * Cloning is cheap: `db` wraps a reference-counted pool, and the other fields
 * are behind an `Arc`.
 */
#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub config: Arc<Config>,
    /** Apps that currently have a deploy running (one at a time per app). */
    pub inflight: Arc<Mutex<HashSet<Uuid>>>,
    /** The GitHub App used to clone private repos, when one is configured. */
    pub github: Option<Arc<GithubApp>>,
}

impl AppState {
    /** Creates the state with no deploys in flight. */
    pub fn new(config: Config, db: Database) -> Self {
        AppState {
            db,
            config: Arc::new(config),
            inflight: Arc::new(Mutex::new(HashSet::new())),
            github: None,
        }
    }

    /** Attaches a configured GitHub App. */
    pub fn with_github(mut self, github: Option<GithubApp>) -> Self {
        self.github = github.map(Arc::new);
        self
    }

    /** Returns whether `app_id` currently has a deploy running. */
    pub fn is_deploying(&self, app_id: Uuid) -> bool {
        self.inflight.lock().unwrap().contains(&app_id)
    }
}
