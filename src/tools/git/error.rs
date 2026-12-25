/*!
 * Why a git command failed, and what the user can do about it.
 */

/**
 * Why a git command failed.
 */
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("tharhosting can't access this repository")]
    AccessDenied,

    #[error("the branch \"{0}\" doesn't exist in this repository")]
    BranchNotFound(String),

    #[error("couldn't reach the git server")]
    Network,

    #[error("couldn't get a GitHub token: {0}")]
    Token(String),

    #[error("couldn't run git: {0}")]
    Io(#[from] std::io::Error),

    /// Anything we don't recognize, with git's own output.
    #[error("failed to clone repo: {0}")]
    Other(String),
}

impl GitError {
    pub(super) fn from_output(output: &str, branch: &str) -> Self {
        if output.contains("could not read Username")
            || output.contains("Repository not found")
            || output.contains("Authentication failed")
        {
            Self::AccessDenied
        } else if output.contains("Remote branch") {
            Self::BranchNotFound(branch.to_string())
        } else if output.contains("Could not resolve host") {
            Self::Network
        } else {
            Self::Other(output.trim().to_string())
        }
    }

    /// What the user can do about it, if anything.
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::AccessDenied => Some(
                "If it's private, authenticate with tharhosting github app, then deploy again.",
            ),
            Self::BranchNotFound(_) => Some("Check the branch in the app's settings."),
            Self::Network => Some("Check the server's internet connection."),
            Self::Token(_) => {
                Some("Check the server's GitHub App settings and internet connection.")
            }
            Self::Io(_) | Self::Other(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_output_becomes_a_clear_error() {
        let denied =
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled";
        assert!(matches!(
            GitError::from_output(denied, "main"),
            GitError::AccessDenied
        ));

        let missing = "fatal: Remote branch dev not found in upstream origin";
        assert!(matches!(
            GitError::from_output(missing, "dev"),
            GitError::BranchNotFound(branch) if branch == "dev"
        ));

        assert!(matches!(
            GitError::from_output("something new", "main"),
            GitError::Other(_)
        ));
    }
}
