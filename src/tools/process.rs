/*!
 * Helpers for running an external command, shared by the `git` and `docker`
 * wrappers. They differ only in where the command's output goes:
 * [`capture_stdout`] hands it back to the caller, [`stream_to_log`] appends it
 * to a deploy log.
 *
 * Both close the command's stdin, so a command can never block waiting for
 * input, and both treat a non-zero exit status as an error.
 */

use std::process::Stdio;

use tokio::process::Command;

use crate::logging::DeployLogging;

/**
 * Runs `cmd` and returns its trimmed stdout.
 *
 * # Errors
 *
 * Returns the command's trimmed stderr if it exits with a non-zero status, or
 * the OS error message if it can't be started.
 */
pub async fn capture_stdout(mut cmd: Command) -> Result<String, String> {
    let output = cmd
        .stdin(Stdio::null())
        // spawn the child process and connect its stderr and out to pipes
        .output()
        .await
        .map_err(|e| e.to_string())?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/**
 * Runs `cmd` with its stdout and stderr appended to the deploy `log`.
 *
 * `shown` is the command line echoed into the log as `$ <shown>`. It is passed
 * separately from `cmd` so that secrets (such as env values) can be redacted.
 *
 * # Errors
 *
 * Returns a message if the log can't be handed to the command, the command
 * fails to start, or it exits with a non-zero status.
 */
pub async fn stream_to_log(
    mut cmd: Command,
    shown: &str,
    log: &DeployLogging,
) -> Result<(), String> {
    log.write_line(&format!("$ {shown}"));

    let stdout = log.as_stdio().map_err(|e| e.to_string())?;
    let stderr = log.as_stdio().map_err(|e| e.to_string())?;

    let status = cmd
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .status()
        .await
        .map_err(|e| format!("failed to start `{shown}`: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("`{shown}` failed ({status})"))
    }
}
