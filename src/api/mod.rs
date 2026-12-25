/*!
 * The REST API.
 *
 * - [`routes`]: the router and the app/deployment handlers
 * - [`webhook`]: the GitHub push webhook
 * - [`auth`]: bearer-token middleware
 * - [`error`]: the shared error type and how it becomes a response
 * - [`dto`]: the data shapes clients and webhooks send, and the ones we return
 */

pub mod auth;
pub mod dto;
pub mod error;
pub mod logging;
pub mod routes;
pub mod webhook;
pub use routes::router;
