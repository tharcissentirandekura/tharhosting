/*!
 * Helpers shared by route handlers.
 */

use super::super::error::ApiResult;
use crate::context::AppContext;
use crate::db::model::App;

/**
 * Finds an app by id or name, or fails with 404.
 */
pub async fn find_app(context: &AppContext, key: &str) -> ApiResult<App> {
    context.apps.get(key).await
}
