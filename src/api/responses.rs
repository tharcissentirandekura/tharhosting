/*!
 * Response views returned by HTTP handlers.
 */

use serde::Serialize;

use crate::db::model::App;
use crate::state::AppState;

/**
 * What the API returns for an app: the stored fields plus its public URL and
 * live container state.
 */
#[derive(Serialize)]
pub struct AppView {
    #[serde(flatten)]
    app: App,
    /** The public URL of the app. */
    url: String,
    /** Live container state from docker, if a container exists. */
    container: Option<String>,
}

/**
 * Wraps `app` into an [`AppView`], adding its public URL.
 */
pub fn app_view(state: &AppState, app: App, container: Option<String>) -> AppView {
    AppView {
        url: format!("http://{}:{}", state.config.public_host, app.host_port),
        app,
        container,
    }
}
