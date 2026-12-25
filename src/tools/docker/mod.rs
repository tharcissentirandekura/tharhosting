/*!
 * Everything that talks to the `docker` CLI: the client and its errors.
 */

#[allow(clippy::module_inception)]
mod docker;
mod error;

pub use docker::DockerClient;
pub use error::DockerError;
