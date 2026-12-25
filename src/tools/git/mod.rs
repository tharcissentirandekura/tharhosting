/*!
 * Everything that talks to the `git` CLI: the client and its errors.
 */

mod error;
#[allow(clippy::module_inception)]
mod git;

pub use error::GitError;
pub use git::GitClient;
