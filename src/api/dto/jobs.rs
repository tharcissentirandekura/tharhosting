/*!
 * Query parameters for the job endpoints.
 */

use serde::Deserialize;

use crate::db::JobStatus;

/**
 * Query parameters for listing jobs.
 */
#[derive(Debug, Deserialize)]
pub struct JobQuery {
    /** Only list jobs in this status. */
    pub status: Option<JobStatus>,
}
