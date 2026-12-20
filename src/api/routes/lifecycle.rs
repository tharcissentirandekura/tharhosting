/*!
 * Handlers that change what an app is doing: deploy, start and stop.
 */

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::super::error::{ApiResult, AppError};
use super::super::responses::{AppView, app_view};
use super::shared::{ensure_idle, find_app};
use crate::db::model::{AppStatus, Deployment, Trigger};
use crate::state::AppContext;
use crate::tools::docker;

/**
 * `POST /api/apps/{app}/deploy`: starts a deploy in the background and
 * responds `202 Accepted` with the new deployment.
 */
pub async fn deploy_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<(StatusCode, Json<Deployment>)> {
    let app = find_app(&context, &key).await?;
    let dep = context.deployment.start(app.id, Trigger::Manual).await?;
    Ok((StatusCode::ACCEPTED, Json(dep)))
}

impl AppContext {
    /**
     * Shared by the start and stop endpoints: starts the app's container if
     * `run` is true, stops it otherwise, and records the new status.
     *
     * # Errors
     *
     * 409 if a deploy is running or the app has never been deployed.
     */
    async fn set_running(&self, key: &str, run: bool) -> ApiResult<Json<AppView>> {
        let app = find_app(self, key).await?;
        // Ensure the app is idle before attempting to start or stop it.
        ensure_idle(self, &app)?;
        if app.current_deployment.is_none() {
            return Err(AppError::Conflict("app has never been deployed".into()));
        }
        let docker_bin = &self.config.docker_bin;
        let res = if run {
            docker::start(docker_bin, &app).await
        } else {
            docker::stop(docker_bin, &app).await
        };
        // Return an error if Docker fails to start or stop the container.
        res.map_err(|e| AppError::Internal(format!("docker: {e}")))?;

        let status = if run {
            AppStatus::Running
        } else {
            AppStatus::Stopped
        };
        // Update the app's status in the database.
        let app = self
            .db
            .apps()
            .set_status(app.id, status)
            .await?
            .ok_or(AppError::NotFound("app"))?;

        let container = docker::container_state(docker_bin, &app).await;

        Ok(Json(app_view(self, app, container)))
    }
}

/** `POST /api/apps/{app}/stop`: stops the app's container. */
pub async fn stop_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<AppView>> {
    context.set_running(&key, false).await
}

/** `POST /api/apps/{app}/start`: starts the app's stopped container. */
pub async fn start_app(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<AppView>> {
    context.set_running(&key, true).await
}
