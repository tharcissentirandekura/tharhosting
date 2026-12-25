/*!
 * Repositories: every SQL statement in tharhosting lives in this module,
 * behind methods named after what they do.
 */

mod apps;
mod deployments;
mod jobs;
pub use apps::AppRepo;
pub use deployments::DeploymentRepo;
pub use jobs::{Job, JobRepository, JobStatus};
