/*!
 * HTTP error mapping for domain validation rules.
 *
 * The rules themselves live in [`crate::domain::validation`].
 */

use super::error::AppError;
use crate::domain::validation::{self, ValidationError};

pub use crate::domain::repository::normalize_repo_url;

fn as_api_result(result: Result<(), ValidationError>) -> Result<(), AppError> {
    result.map_err(Into::into)
}

pub fn validate_name(name: &str) -> Result<(), AppError> {
    as_api_result(validation::validate_name(name))
}

pub fn validate_repo_url(url: &str) -> Result<(), AppError> {
    as_api_result(validation::validate_repo_url(url))
}

pub fn validate_branch(branch: &str) -> Result<(), AppError> {
    as_api_result(validation::validate_branch(branch))
}

pub fn validate_env(env: &std::collections::BTreeMap<String, String>) -> Result<(), AppError> {
    as_api_result(validation::validate_env(env))
}

pub fn validate_dockerfile(path: &str) -> Result<(), AppError> {
    as_api_result(validation::validate_dockerfile(path))
}

pub fn validate_port(port: u16) -> Result<(), AppError> {
    as_api_result(validation::validate_port(port))
}
