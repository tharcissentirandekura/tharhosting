/*!
 * Wrapper around the `docker` CLI: builds images, runs and removes the
 * per-app container, and queries its state.
 */

use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

use super::DockerError;
use crate::domain::app::App;
use crate::storage::DeployLogging;
use crate::tools::process::stream_to_log;

/**
 * Runs docker commands for apps. Cheap to clone.
 */
#[derive(Clone)]
pub struct DockerClient {
    bin: String,
    /** Host address that app ports are published on. */
    bind_address: String,
}

impl DockerClient {
    pub fn new(bin: String, bind_address: String) -> Self {
        Self { bin, bind_address }
    }

    /** Starts every docker command, so none can block waiting for input. */
    fn command(&self) -> Command {
        let mut command = Command::new(&self.bin);
        command.stdin(Stdio::null());
        command
    }

    /**
     * Builds `image` from the app's Dockerfile (`app.dockerfile`, relative to
     * `context`), labelled with the app id.
     * Build output is streamed to the `log` file.
     *
     * We fork the docker process and run it with arguments `build -t <image>
     * -f <context>/<dockerfile> --label <label> <context>`. Without `-f`, docker
     * only looks for a file named exactly `Dockerfile`.
     *
     * # Errors
     *
     * Returns `BuildFailed` if `docker build` exits unsuccessfully, or
     * `NotRunning` if that's because Docker isn't running.
     */
    pub async fn build(
        &self,
        app: &App,
        image: &str,
        context: &Path,
        log: &DeployLogging,
    ) -> Result<(), DockerError> {
        let mut cmd = self.command();
        cmd.args(["build", "-t", image, "-f"])
            .arg(context.join(&app.dockerfile))
            .arg("--label")
            .arg(app_label(app))
            .arg(context);
        let shown = format!("docker build -t {image} -f {} .", app.dockerfile);

        if stream_to_log(cmd, &shown, log).await?.success() {
            return Ok(());
        }

        // The output went straight to the log, so ask Docker what's wrong.
        let mut cmd = self.command();
        cmd.args(["version", "--format", "{{.Server.Version}}"]);
        match capture(cmd, app).await {
            Err(DockerError::NotRunning) => Err(DockerError::NotRunning),
            _ => Err(DockerError::BuildFailed),
        }
    }

    /**
     * Removes the app's current container (if any) and starts `image` in its place.
     *
     * The container publishes `container_port` on `bind_address:host_port`,
     * restarts automatically unless stopped, and receives the app's env vars.
     * Env values are masked (`***`) in everything written to the log, so
     * secrets are not leaked.
     *
     * # Errors
     *
     * Returns a `DockerError` if `docker run` exits unsuccessfully. The
     * previous container is already gone by then.
     */
    pub async fn replace_container(
        &self,
        app: &App,
        image: &str,
        log: &DeployLogging,
    ) -> Result<(), DockerError> {
        let name = app.container_name();
        // Ignore failure: there may be no previous container.
        let _ = self.remove_container(app).await;

        let publish = format!(
            "{}:{}:{}",
            self.bind_address, app.host_port, app.container_port
        );
        let mut cmd = self.command();
        cmd.args(["run", "-d", "--name", &name])
            .args(["--restart", "unless-stopped"])
            .args(["--label", &app_label(app)])
            .args(["-p", &publish]);

        // Heroku-style: tell the app which port to listen on unless overridden.
        if !app.env.contains_key("PORT") {
            cmd.arg("-e").arg(format!("PORT={}", app.container_port));
        }
        for (key, value) in &app.env {
            cmd.arg("-e").arg(format!("{key}={value}"));
        }
        cmd.arg(image);

        let masked_env: String = app.env.keys().map(|key| format!(" -e {key}=***")).collect();
        log.write_line(&format!(
            "$ docker run -d --name {name} -p {publish}{masked_env} {image}"
        ));

        // Captured rather than streamed, so it can be masked and classified.
        let output = cmd.output().await?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        for text in [&String::from_utf8_lossy(&output.stdout), &stderr] {
            if !text.trim().is_empty() {
                log.write_line(&mask_env_values(text.trim(), app));
            }
        }

        if output.status.success() {
            Ok(())
        } else {
            Err(DockerError::from_failure(&stderr, output.status, app))
        }
    }

    /**
     * Force-removes the app's container, running or not.
     *
     * # Errors
     *
     * Returns a `DockerError` if docker fails.
     */
    pub async fn remove_container(&self, app: &App) -> Result<(), DockerError> {
        let mut cmd = self.command();
        cmd.args(["rm", "-f", &app.container_name()]);
        match capture(cmd, app).await {
            Ok(_) | Err(DockerError::NoSuchContainer) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /**
     * Stops the app's container without removing it.
     *
     * # Errors
     *
     * Returns a `DockerError` if there is no such container or docker fails.
     */
    pub async fn stop(&self, app: &App) -> Result<(), DockerError> {
        let mut cmd = self.command();
        cmd.args(["stop", &app.container_name()]);
        capture(cmd, app).await.map(drop)
    }

    /**
     * Starts the app's existing, stopped container.
     *
     * # Errors
     *
     * Returns a `DockerError` if there is no such container or docker fails.
     */
    pub async fn start(&self, app: &App) -> Result<(), DockerError> {
        let mut cmd = self.command();
        cmd.args(["start", &app.container_name()]);
        capture(cmd, app).await.map(drop)
    }

    /**
     * Returns the container state as docker reports it (`"running"`, `"exited"`,
     * ...), or `None` if there is no container.
     */
    pub async fn container_state(&self, app: &App) -> Option<String> {
        let mut cmd = self.command();
        cmd.args(["inspect", "-f", "{{.State.Status}}", &app.container_name()]);
        capture(cmd, app).await.ok()
    }

    /**
     * Best-effort removal of every image built for this app.
     *
     * Failures are ignored: images that are missing or still in use are left alone.
     */
    pub async fn remove_images(&self, app: &App) {
        let mut list = self.command();
        list.args(["images", "-q", "--filter"])
            .arg(format!("label={}", app_label(app)));
        let Ok(output) = capture(list, app).await else {
            return;
        };

        let mut ids: Vec<&str> = output.lines().filter(|line| !line.is_empty()).collect();
        ids.dedup();
        if ids.is_empty() {
            return;
        }

        let mut remove = self.command();
        remove.args(["rmi", "-f"]).args(&ids);
        let _ = capture(remove, app).await;
    }
}

/**
 * The `key=value` label attached to every image and container we create, so
 * that everything belonging to one app can be found again by `app.id`.
 */
fn app_label(app: &App) -> String {
    const LABEL_KEY: &str = "tharhosting.app";
    format!("{LABEL_KEY}={}", app.id)
}

/**
 * Replaces the app's env values with `***` wherever they appear in `text`.
 * Longest first, so a value that contains another one is masked whole.
 */
pub(super) fn mask_env_values(text: &str, app: &App) -> String {
    let mut values: Vec<&String> = app.env.values().filter(|v| !v.is_empty()).collect();
    values.sort_by_key(|value| std::cmp::Reverse(value.len()));

    values
        .into_iter()
        .fold(text.to_string(), |text, value| text.replace(value, "***"))
}

/** Runs `cmd` for `app` and returns its trimmed stdout. */
async fn capture(mut cmd: Command, app: &App) -> Result<String, DockerError> {
    let output = cmd.output().await?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(DockerError::from_failure(&stderr, output.status, app))
    }
}
