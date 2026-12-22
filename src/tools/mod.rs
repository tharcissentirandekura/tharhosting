/*!
 * Thin async wrappers around the external command-line tools tharhosting
 * drives: `git` and `docker`. The shared command-running helper lives in
 * [`process`]; deploy-log output goes through [`crate::logging::DeployLogging`].
 */

pub mod docker;
pub mod git;
pub mod github_app;
mod process;
