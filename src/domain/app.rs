/*!
 * Pure application defaults and rules.
 */

/**
 * Returns the default Dockerfile path when an app doesn't specify one.
 */
pub fn default_dockerfile() -> String {
    "Dockerfile".into()
}
