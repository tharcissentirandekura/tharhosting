/*!
 * Repositories: every SQL statement in tharhosting lives in this module,
 * behind methods named after what they do.
 */

mod apps;
mod deployments;

pub use apps::{AppPatch, AppRepo};
pub use deployments::DeploymentRepo;
