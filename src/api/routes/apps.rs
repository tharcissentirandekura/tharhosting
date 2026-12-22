/*!
 * Handlers for app records: list, get, create, update and delete.
 */

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;

use super::super::error::ApiResult;
use super::super::requests::*;
use super::super::responses::{AppView, app_view};
use crate::context::AppContext;
use crate::db::model::Trigger;
use crate::domain::app::AppPatch;
use crate::services::apps::NewApp;

/**
 * `GET /api/apps`: lists all apps. Container state is left out (`None`) to
 * avoid running a docker command per app.
 */
pub async fn list_apps(State(context): State<AppContext>) -> ApiResult<Json<Vec<AppView>>> {
    let apps = context.apps.list().await?;
    Ok(Json(
        apps.into_iter()
            .map(|a| app_view(&context, a, None))
            .collect(),
    ))
}

/**
 * `GET /api/apps/{app}`: returns one app, including its live container state.
 */
pub async fn get_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<AppView>> {
    let app = context.apps.get(&key).await?;
    let container = context.apps.container_state(&app).await;
    Ok(Json(app_view(&context, app, container)))
}

/**
 * `POST /api/apps`: validates the request, registers the app on the next free
 * host port, and optionally starts its first deploy. Responds `201 Created`.
 *
 * # Errors
 *
 * 400 for invalid input, 409 if the name is already taken.
 */
pub async fn create_app(
    State(context): State<AppContext>,
    Json(req): Json<CreateAppRequest>,
) -> ApiResult<impl IntoResponse> {
    let deploy = req.deploy;
    let app = context
        .apps
        .create(NewApp {
            name: req.name,
            repo_url: req.repo_url,
            branch: req.branch,
            dockerfile: req.dockerfile,
            container_port: req.container_port,
            env: req.env,
        })
        .await?;

    log::info!("created app {} on host port {}", app.name, app.host_port);

    let deployment = if deploy {
        Some(context.deployments.deploy(app.id, Trigger::Manual).await?)
    } else {
        None
    };

    let app = context.apps.get(&app.id.to_string()).await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "app": app_view(&context, app, None), "deployment": deployment })),
    ))
}

/**
 * `PATCH /api/apps/{app}`: changes only the fields present in the request.
 * Changes take effect on the next deploy, not on the running container.
 */
pub async fn update_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
    Json(req): Json<UpdateAppRequest>,
) -> ApiResult<Json<AppView>> {
    let patch = AppPatch {
        repo_url: req.repo_url,
        branch: req.branch,
        dockerfile: req.dockerfile,
        container_port: req.container_port,
        env: req.env,
    };
    let app = context.apps.update(&key, patch).await?;

    // Changes take effect on the next deploy.
    Ok(Json(app_view(&context, app, None)))
}

/**
 * `DELETE /api/apps/{app}`: removes the app's container, images, checkout,
 * records and deploy logs. Responds `204 No Content`.
 *
 * Cleanup of docker and files is best-effort. Only the database update must
 * succeed.
 *
 * # Errors
 *
 * 409 if a deploy is running.
 */
pub async fn delete_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<StatusCode> {
    context.apps.delete(&key).await?;
    Ok(StatusCode::NO_CONTENT)
}
