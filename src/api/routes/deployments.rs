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
use crate::context::AppContext;
use crate::db::model::Deployment;

/**
 * `GET /api/apps/{app}/deployments`: lists the app's deployments, newest first.
 */
pub async fn list_deployments(
    State(context): State<AppContext>,
    Path(key): Path<String>,
) -> ApiResult<Json<Vec<Deployment>>> {
    let app = find_app(&context, &key).await?;
    let deps = context.deployment.list_for_app(app.id).await?;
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
    Ok(Json(context.deployment.get(id).await?))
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
    let logs = context.deployment.read_logs(id, q.offset).await?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            ),
            (
                header::HeaderName::from_static("x-log-offset"),
                logs.next_offset.to_string(),
            ),
            (
                header::HeaderName::from_static("x-deploy-done"),
                logs.done.to_string(),
            ),
        ],
        logs.bytes,
    ))
}
