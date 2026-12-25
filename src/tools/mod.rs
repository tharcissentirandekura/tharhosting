/*!
 * Thin async wrappers around the external command-line tools tharhosting
 * drives: `git` and `docker`. The shared command-running helper lives in
 * [`process`]; deploy-log output goes through [`crate::storage::DeployLogging`].
 */

pub mod docker;
pub mod git;
pub mod github_app;
mod process;

pub use docker::{DockerClient, DockerError};
pub use git::{GitClient, GitError};
pub use github_app::GithubApp;
