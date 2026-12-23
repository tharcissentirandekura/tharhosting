/*!
 * Database persistence: the connection ([`database`]), the data model
 * ([`model`]), and every SQL query, grouped by table, in [`repo`].
 *
 * Code outside this module reaches the database only through
 * [`database::Database`]'s repositories, never through raw SQL.
 */

pub mod database;
pub mod errors;
pub mod model;
pub mod repo;

pub use repo::{AppRepo, DeploymentRepo, JobRepository, Job};
pub use database::Database;