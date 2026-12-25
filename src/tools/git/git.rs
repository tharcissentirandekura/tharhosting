/*!
 * Wrapper around the `git` CLI: gets an app's code, logging in as the GitHub
 * App when it has access to the repository.
 */

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use tokio::process::Command;

use super::GitError;
use crate::domain::repository::{normalize_repo_url, redact_credentials};
use crate::tools::GithubApp;
use crate::tools::process::capture_stdout;

/**
 * Gets the code of apps. Cheap to clone.
 */
#[derive(Clone)]
pub struct GitClient {
    bin: String,
    /** Shared by every clone of this client, because it holds the token cache. */
    github: Option<Arc<GithubApp>>,
}

impl GitClient {
    /** Without a GitHub App, only repositories that need no login can be fetched. */
    pub fn new(bin: String, github: Option<Arc<GithubApp>>) -> Self {
        Self { bin, github }
    }

    /**
     * Gets the latest code on `branch` into `dest`, which must not exist yet.
     * Returns its commit SHA, or `None` if that can't be read.
     *
     * Logs in as the GitHub App if it's installed on the repository. Otherwise
     * `repo_url` is cloned as it is.
     *
     * # Errors
     *
     * Returns a `GitError` if GitHub won't issue a token or the clone fails.
     */
    pub async fn fetch(
        &self,
        repo_url: &str,
        branch: &str,
        dest: &Path,
    ) -> Result<Option<String>, GitError> {
        let token = match &self.github {
            Some(github) => github
                .token_for_repo(repo_url)
                .await
                .map_err(GitError::Token)?,
            None => None,
        };

        // Authentication requires an HTTPS repository URL.
        let clone_url = match &token {
            Some(_) => {
                let repo = normalize_repo_url(repo_url);
                log::info!("cloning {repo} as the GitHub App");
                format!("https://{repo}.git")
            }
            None => repo_url.to_string(),
        };

        self.clone_repo(&clone_url, branch, dest, token.as_deref())
            .await?;

        Ok(self.head_commit(dest).await.ok())
    }

    /// Starts every git command, so none can use the host's saved logins.
    fn command(&self) -> Command {
        let mut command = Command::new(&self.bin);
        command
            .args(["-c", "credential.helper="])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C");
        command
    }

    /**
     * Shallow-clones a single branch of `url` into `dest`, which must not exist yet.
     *
     * Only the latest commit is fetched (`--depth 1`), which keeps clones fast.
     * The `--` before the URL stops git from ever reading the URL as a
     * command-line option.
     *
     * With a GitHub App installation `token`, git authenticates to github.com over
     * https. The token is handed to git through `GIT_CONFIG_*` environment
     * variables, so it never appears in the process list, the deploy log, or the
     * checkout's `.git/config`.
     *
     * # Errors
     *
     * Returns a `GitError` saying why the clone failed, for example because the
     * branch doesn't exist or the repository is private. Git's own output goes
     * to the server log, without any login that was part of `url`.
     */
    async fn clone_repo(
        &self,
        url: &str,
        branch: &str,
        dest: &Path,
        token: Option<&str>,
    ) -> Result<(), GitError> {
        let mut cmd = self.command();
        cmd.args(["clone", "--depth", "1", "--branch", branch, "--", url])
            .arg(dest);

        if let Some(token) = token {
            // Scoped to github.com so the header is never sent to another host.
            const HEADER_KEY: &str = "http.https://github.com/.extraheader";

            let basic = BASE64_STANDARD.encode(format!("x-access-token:{token}"));
            cmd.env("GIT_CONFIG_COUNT", "1")
                .env("GIT_CONFIG_KEY_0", HEADER_KEY)
                .env(
                    "GIT_CONFIG_VALUE_0",
                    format!("AUTHORIZATION: basic {basic}"),
                );
        }

        let output = cmd.stdin(Stdio::null()).output().await?;

        if !output.status.success() {
            let stderr = redact_credentials(&String::from_utf8_lossy(&output.stderr), url);
            let shown_url = redact_credentials(url, url);
            log::warn!(
                "cloning {shown_url} failed ({}): {}",
                output.status,
                stderr.trim()
            );

            if stderr.trim().is_empty() {
                return Err(GitError::Other(format!("git failed ({})", output.status)));
            }
            return Err(GitError::from_output(&stderr, branch));
        }

        Ok(())
    }

    /**
     * Returns the full commit SHA that `HEAD` points to in the repository at `repo`.
     *
     * # Errors
     *
     * Returns git's error output if `repo` is not a git repository.
     */
    async fn head_commit(&self, repo: &Path) -> Result<String, String> {
        let mut cmd = self.command();
        cmd.arg("-C").arg(repo).args(["rev-parse", "HEAD"]);
        capture_stdout(cmd).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /** Runs git in `dir`, without depending on the machine's git identity. */
    fn git(dir: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    #[tokio::test]
    async fn fetch_gets_the_code_and_its_commit() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("Dockerfile"), "FROM scratch").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        let commit = git(&repo, &["rev-parse", "HEAD"]);

        let client = GitClient::new("git".into(), None);
        let url = format!("file://{}", repo.display());

        let dest = dir.path().join("checkout");
        let fetched = client.fetch(&url, "main", &dest).await.unwrap();
        assert_eq!(fetched, Some(commit));
        assert!(dest.join("Dockerfile").is_file());

        let missing = client.fetch(&url, "dev", &dir.path().join("other")).await;
        assert!(matches!(missing, Err(GitError::BranchNotFound(branch)) if branch == "dev"));
    }
}
