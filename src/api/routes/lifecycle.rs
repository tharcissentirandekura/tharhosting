/*!
 * Handlers that change what an app is doing: deploy, start and stop.
 */

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::super::error::ApiResult;
use super::super::responses::{AppView, app_view};
use crate::context::AppContext;
use crate::db::model::{Deployment, Trigger};

/**
 * `POST /api/apps/{app}/deploy`: starts a deploy in the background and
 * responds `202 Accepted` with the new deployment.
 */
pub async fn deploy_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<(StatusCode, Json<Deployment>)> {
    let app = context.apps.get(&key).await?;
    let deployment = context.deployments.deploy(app.id, Trigger::Manual).await?;
    Ok((StatusCode::ACCEPTED, Json(deployment)))
}

async fn set_running(context: &AppContext, key: &str, run: bool) -> ApiResult<Json<AppView>> {
    let app = if run {
        context.apps.start(key).await?
    } else {
        context.apps.stop(key).await?
    };
    let container = context.apps.container_state(&app).await;
    Ok(Json(app_view(context, app, container)))
}

/** `POST /api/apps/{app}/stop`: stops the app's container. */
pub async fn stop_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<AppView>> {
    set_running(&context, &key, false).await
}

/** `POST /api/apps/{app}/start`: starts the app's stopped container. */
pub async fn start_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<AppView>> {
    set_running(&context, &key, true).await
}
