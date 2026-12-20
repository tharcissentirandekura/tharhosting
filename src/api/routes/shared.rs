/*!
 * Helpers shared by route handlers: looking up apps and guarding against
 * concurrent deploys.
 */

use super::super::error::{ApiResult, AppError};
use crate::db::model::App;
use crate::state::AppContext;

/**
 * Finds an app by id or name, or fails with 404.
 */
pub async fn find_app(context: &AppContext, key: &str) -> ApiResult<App> {
    context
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
pub fn ensure_idle(context: &AppContext, app: &App) -> ApiResult<()> {
    if context.is_deploying(app.id) {
        Err(AppError::Conflict(
            "a deploy is in progress for this app".into(),
        ))
    } else {
        Ok(())
    }
}
