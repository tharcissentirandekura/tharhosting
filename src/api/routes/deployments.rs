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
use crate::context::AppContext;
use crate::db::model::Deployment;

/**
 * `GET /api/apps/{app}/deployments`: lists the app's deployments, newest first.
 */
pub async fn list_deployments(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<Vec<Deployment>>> {
    let app = context.apps.get(&key).await?;
    let deployments = context.deployments.list_for_app(app.id).await?;
    Ok(Json(deployments))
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
    Ok(Json(context.deployments.get(id).await?))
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
    let chunk = context.deployments.read_log(id, q.offset).await?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            ),
            (
                header::HeaderName::from_static("x-log-offset"),
                chunk.next_offset.to_string(),
            ),
            (
                header::HeaderName::from_static("x-deploy-done"),
                chunk.done.to_string(),
            ),
        ],
        chunk.bytes,
    ))
}
