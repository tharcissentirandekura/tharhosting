/*!
 * Helpers for running an external command, used by the `git` and `docker`
 * wrappers. They differ in where the command's output goes:
 * [`capture_stdout`] hands it back to the caller, [`stream_to_log`] appends it
 * to a deploy log.
 *
 * Both close the command's stdin, so a command can never block waiting for
 * input.
 */

use std::io;
use std::process::{ExitStatus, Stdio};

use tokio::process::Command;

use crate::storage::DeployLogging;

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
 * Runs `cmd` with its stdout and stderr appended to the deploy `log`, and
 * returns how it exited.
 *
 * `shown` is the command line echoed into the log as `$ <shown>`. It is passed
 * separately from `cmd` so that secrets (such as env values) can be redacted.
 *
 * # Errors
 *
 * Returns the I/O error if the log can't be handed to the command or the
 * command fails to start.
 */
pub async fn stream_to_log(
    mut cmd: Command,
    shown: &str,
    log: &DeployLogging,
) -> io::Result<ExitStatus> {
    log.write_line(&format!("$ {shown}"));

    cmd.stdin(Stdio::null())
        .stdout(log.as_stdio()?)
        .stderr(log.as_stdio()?)
        .status()
        .await
}
