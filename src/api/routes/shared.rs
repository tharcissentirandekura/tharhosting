/*!
 * Helpers shared by route handlers: looking up apps and guarding against
 * concurrent deploys.
 */

use super::super::error::{ApiResult, AppError};
use crate::db::model::App;
use crate::state::AppState;

/**
 * Finds an app by id or name, or fails with 404.
 */
pub async fn find_app(state: &AppState, key: &str) -> ApiResult<App> {
    state
        .db
        .apps()
        .find(key)
        .await?
        .ok_or(AppError::NotFound("app"))
}

/**
 * Fails with 409 if `app` has a deploy running, so that it can't be deleted,
 * started or stopped mid-deploy.
 */
pub fn ensure_idle(state: &AppState, app: &App) -> ApiResult<()> {
    if state.is_deploying(app.id) {
        Err(AppError::Conflict(
            "a deploy is in progress for this app".into(),
        ))
    } else {
        Ok(())
    }
}
