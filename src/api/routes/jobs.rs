/*!
 * Handlers for the job queue: list all jobs or one app's, and get one.
 */

use axum::Json;
use axum::extract::{Path, Query, State};
use uuid::Uuid;

use super::super::dto::JobQuery;
use super::super::error::{ApiResult, AppError};
use crate::context::AppContext;
use crate::db::Job;

/**
 * `GET /api/jobs`: lists the most recent jobs, newest first.
 *
 * Pass `?status=queued` (or any other job status) to see only those jobs.
 */
pub async fn list_jobs(
    State(context): State<AppContext>,
    Query(q): Query<JobQuery>,
) -> ApiResult<Json<Vec<Job>>> {
    Ok(Json(context.jobs.list(q.status).await?))
}

/**
 * `GET /api/apps/{app}/jobs`: lists the app's most recent jobs, newest first.
 * Takes the same `?status=` filter as `GET /api/jobs`.
 */
pub async fn list_app_jobs(
    State(context): State<AppContext>,
    Path(key): Path<String>,
    Query(q): Query<JobQuery>,
) -> ApiResult<Json<Vec<Job>>> {
    let app = context.apps.get(&key).await?;
    Ok(Json(context.jobs.list_for_app(app.id, q.status).await?))
}

/**
 * `GET /api/jobs/{id}`: returns one job. A malformed id is reported as 404,
 * since no such job can exist.
 */
pub async fn get_job(
    State(context): State<AppContext>,
    Path(id): Path<String>,
) -> ApiResult<Json<Job>> {
    let id = Uuid::parse_str(&id).map_err(|_| AppError::NotFound("job"))?;
    Ok(Json(context.jobs.get(id).await?))
}
