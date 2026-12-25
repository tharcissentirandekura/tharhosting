/*!
 * Data transfer objects: the shapes of the data that goes in and out of the
 * HTTP API. They only carry data; the rules live in the domain layer.
 *
 * - `apps`, `deployments`, `jobs`: what clients send to the matching routes
 * - `github`: what GitHub's webhook sends
 * - `responses`: what handlers return
 *
 * Validation is handled by the domain layer after deserialization.
 */

mod apps;
mod deployments;
mod github;
mod jobs;
mod responses;

pub use apps::{CreateAppRequest, UpdateAppRequest};
pub use deployments::LogQuery;
pub use github::{GithubPush, GithubRepo};
pub use jobs::JobQuery;
pub use responses::{AppView, app_view};
