/*!
 * Query parameters for the deployment endpoints.
 */

use serde::Deserialize;

/**
 * Query parameters for reading a deployment's logs.
 *
 * `offset` lets a client resume from the byte position where it stopped, which
 * is how log tailing works without re-sending the whole file.
 */
#[derive(Debug, Deserialize)]
pub struct LogQuery {
    /** Byte offset to resume from (for tailing). */
    #[serde(default)]
    pub offset: u64,
}
