/*!
 * Handlers for deployment history: list an app's deployments, get one, and
 * read its log.
 */

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use uuid::Uuid;

use super::super::error::{ApiResult, AppError};
use super::super::requests::LogQuery;
use super::shared::find_app;
use crate::db::model::{Deployment, DeploymentStatus};
use crate::state::AppContext;

/**
 * `GET /api/apps/{app}/deployments`: lists the app's deployments, newest first.
 */
pub async fn list_deployments(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<Vec<Deployment>>> {
    let app = find_app(&context, &key).await?;
    let deps = context.db.deployments().list_for_app(app.id).await?;
    Ok(Json(deps))
}

/**
 * Parses a deployment id from the URL. A malformed id is reported as 404,
 * since no such deployment can exist.
 */
fn parse_id(id: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(id).map_err(|_| AppError::NotFound("deployment"))
}

/**
 * `GET /api/deployments/{id}`: returns one deployment.
 */
pub async fn get_deployment(
    State(context): State<AppContext>,
    Path(id): Path<String>,
) -> ApiResult<Json<Deployment>> {
    let id = parse_id(&id)?;
    context
        .db
        .deployments()
        .get(id)
        .await?
        .map(Json)
        .ok_or(AppError::NotFound("deployment"))
}

/**
 * `GET /api/deployments/{id}/logs`: returns the deploy log as plain text.
 *
 * Pass `?offset=N` (taken from the previous response's `x-log-offset` header)
 * to fetch only new output. The `x-deploy-done` header is `true` once the
 * deployment has finished, so a client knows when to stop polling.
 */
pub async fn deployment_logs(
    State(context): State<AppContext>,
    Path(id): Path<String>,
    Query(q): Query<LogQuery>,
) -> ApiResult<impl IntoResponse> {
    let id = parse_id(&id)?;
    let deployment = context
        .db
        .deployments()
        .get(id)
        .await?
        .ok_or(AppError::NotFound("deployment"))?;
    let bytes = match tokio::fs::read(context.deployment.log_path(id)).await {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    let start = (q.offset as usize).min(bytes.len());
    let next = bytes.len().to_string();
    let done = matches!(
        deployment.status,
        DeploymentStatus::Succeeded | DeploymentStatus::Failed
    );
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            ),
            (header::HeaderName::from_static("x-log-offset"), next),
            (
                header::HeaderName::from_static("x-deploy-done"),
                done.to_string(),
            ),
        ],
        bytes[start..].to_vec(),
    ))
}
