/*!
 * The REST API.
 *
 * - [`routes`]: the router and the app/deployment handlers
 * - [`webhook`]: the GitHub push webhook
 * - [`auth`]: bearer-token middleware
 * - [`error`]: the shared error type and how it becomes a response
 * - [`requests`]: incoming API and webhook data shapes
 * - [`responses`]: API response views
 * - [`validation`]: HTTP error mapping for domain validation
 */

pub mod auth;
pub mod error;
pub mod github;
pub mod logging;
pub mod payloads;
pub mod requests;
pub mod responses;
pub mod routes;
pub mod validation;
pub mod webhook;
pub use routes::router;
