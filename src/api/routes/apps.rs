/*!
 * Handlers for app records: list, get, create, update and delete.
 */

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::Utc;
use serde_json::json;
use std::collections::HashSet;
use uuid::Uuid;

use super::super::error::{ApiResult, AppError};
use super::super::requests::*;
use super::super::responses::{AppView, app_view};
use super::super::validation::*;
use super::shared::{ensure_idle, find_app};
use crate::db::errors::DbError;
use crate::db::model::{App, AppStatus, Trigger};
use crate::db::repo::AppPatch;
use crate::state::AppContext;
use crate::tools::docker;

/**
 * `GET /api/apps`: lists all apps. Container state is left out (`None`) to
 * avoid running a docker command per app.
 */
pub async fn list_apps(State(context): State<AppContext>) -> ApiResult<Json<Vec<AppView>>> {
    let apps = context.db.apps().list().await?;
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
    let app = find_app(&context, &key).await?;
    let container = docker::container_state(&context.config.docker_bin, &app).await;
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
    validate_name(&req.name)?;
    validate_repo_url(&req.repo_url)?;
    validate_branch(&req.branch)?;
    validate_dockerfile(&req.dockerfile)?;
    validate_port(req.container_port)?;
    validate_env(&req.env)?;

    let start_range = context.config.port_range_start;
    let used = context.db.apps().used_host_ports().await?;
    let host_port = next_free_port(&used, start_range)
        .ok_or_else(|| AppError::Internal("no free host ports left".into()))?;

    let now = Utc::now();
    let app = App {
        id: Uuid::new_v4(),
        name: req.name,
        repo_url: req.repo_url,
        branch: req.branch,
        dockerfile: req.dockerfile,
        container_port: req.container_port,
        host_port,
        env: req.env,
        status: AppStatus::Created,
        current_deployment: None,
        created_at: now,
        updated_at: now,
    };
    // The UNIQUE constraints on `name` and `host_port` reject duplicates,
    // including ones from a request that raced this one.
    context.db.apps().insert(&app).await.map_err(|e| match e {
        DbError::Conflict(column) if column == "apps.name" => {
            AppError::Conflict(format!("app {:?} already exists", app.name))
        }
        other => other.into(),
    })?;

    log::info!("created app {} on host port {}", app.name, app.host_port);

    let deployment = if req.deploy {
        Some(context.deployment.start(app.id, Trigger::Manual).await?)
    } else {
        None
    };

    let app = find_app(&context, &app.id.to_string()).await?;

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
    if let Some(u) = &req.repo_url {
        validate_repo_url(u)?;
    }
    if let Some(b) = &req.branch {
        validate_branch(b)?;
    }
    if let Some(f) = &req.dockerfile {
        validate_dockerfile(f)?;
    }
    if let Some(p) = req.container_port {
        validate_port(p)?;
    }
    if let Some(e) = &req.env {
        validate_env(e)?;
    }

    let id = find_app(&context, &key).await?.id;

    let patch = AppPatch {
        repo_url: req.repo_url,
        branch: req.branch,
        dockerfile: req.dockerfile,
        container_port: req.container_port,
        env: req.env,
    };
    let app = context
        .db
        .apps()
        .update(id, patch)
        .await?
        .ok_or(AppError::NotFound("app"))?;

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
    let app = find_app(&context, &key).await?;
    // Ensure no deploy is running.
    ensure_idle(&context, &app)?;

    let docker_bin = &context.config.docker_bin;
    let _ = docker::remove_container(docker_bin, &app).await;
    docker::remove_images(docker_bin, &app).await;
    let _ = tokio::fs::remove_dir_all(context.config.builds_dir().join(app.id.to_string())).await;

    let removed = context.db.apps().delete(app.id).await?;
    // Remove the deployment logs.
    for id in removed {
        let _ = tokio::fs::remove_file(context.deployment.log_path(id)).await;
    }

    log::info!("deleted app {}", app.name);

    Ok(StatusCode::NO_CONTENT)
}

/**
 * Returns the smallest port >= `start` that is not in `used` and can currently
 * be bound on this machine, or `None` if there is none.
 */
fn next_free_port(used: &HashSet<u16>, start: u16) -> Option<u16> {
    (start..=u16::MAX)
        .find(|p| !used.contains(p) && std::net::TcpListener::bind(("0.0.0.0", *p)).is_ok())
}
