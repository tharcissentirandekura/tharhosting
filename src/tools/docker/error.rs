/*!
 * Why a docker command failed, and what the user can do about it.
 */

use std::process::ExitStatus;

use super::docker::mask_env_values;
use crate::domain::app::App;

/**
 * Why a docker command failed.
 */
#[derive(Debug, thiserror::Error)]
pub enum DockerError {
    #[error("the image build failed")]
    BuildFailed,
    #[error("the container doesn't exist")]
    NoSuchContainer,
    #[error("port {0} is already in use on the server")]
    PortInUse(u16),

    #[error("Docker isn't running on the server")]
    NotRunning,
    #[error("couldn't run docker: {0}")]
    Io(#[from] std::io::Error),

    /** Anything we don't recognize, with Docker's own output. */
    #[error("docker failed: {0}")]
    Other(String),
}

impl DockerError {
    /** Works out what went wrong from Docker's error output for `app`. */
    fn from_output(output: &str, app: &App) -> Self {
        if output.contains("Cannot connect to the Docker daemon")
            || output.contains("failed to connect to the docker API")
        {
            Self::NotRunning
        } else if output.contains("port is already allocated")
            || output.contains("address already in use")
        {
            Self::PortInUse(app.host_port)
        } else if output.contains("No such container") {
            Self::NoSuchContainer
        } else {
            Self::Other(mask_env_values(output.trim(), app))
        }
    }

    /** Like `from_output`, but a silent failure is reported by its exit status. */
    pub(super) fn from_failure(stderr: &str, status: ExitStatus, app: &App) -> Self {
        if stderr.trim().is_empty() {
            Self::Other(status.to_string())
        } else {
            Self::from_output(stderr, app)
        }
    }

    /** What the user can do about it, if anything. */
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::BuildFailed => Some("The deploy log shows the build output."),
            Self::PortInUse(_) => {
                Some("Stop whatever is using that port on the server, then deploy again.")
            }
            Self::NoSuchContainer => Some("Deploy the app again to recreate it"),
            Self::NotRunning => Some("Start Docker on the server, then try again."),
            Self::Io(_) | Self::Other(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::Utc;
    use uuid::Uuid;

    use super::*;
    use crate::domain::app::AppStatus;

    fn app(env: &[(&str, &str)]) -> App {
        let now = Utc::now();
        App {
            id: Uuid::new_v4(),
            name: "site".into(),
            repo_url: "https://example.com/test/site".into(),
            branch: "main".into(),
            dockerfile: App::default_dockerfile(),
            container_port: 80,
            host_port: 10002,
            env: env
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
            status: AppStatus::Created,
            current_deployment: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn docker_output_becomes_a_clear_error() {
        let app = app(&[]);

        for not_running in [
            "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. \
             Is the docker daemon running?",
            "failed to connect to the docker API at unix:///var/run/docker.sock; \
             check if the path is correct and if the daemon is running",
        ] {
            assert!(matches!(
                DockerError::from_output(not_running, &app),
                DockerError::NotRunning
            ));
        }

        for port_in_use in [
            "docker: Error response from daemon: driver failed programming external \
             connectivity: Bind for 0.0.0.0:10002 failed: port is already allocated",
            "Error response from daemon: failed to bind host port for \
             0.0.0.0:10002: address already in use",
        ] {
            assert!(matches!(
                DockerError::from_output(port_in_use, &app),
                DockerError::PortInUse(10002)
            ));
        }

        for no_container in [
            "Error: No such container: th-site\n",
            "Error response from daemon: No such container: th-site",
        ] {
            assert!(matches!(
                DockerError::from_output(no_container, &app),
                DockerError::NoSuchContainer
            ));
        }

        assert!(matches!(
            DockerError::from_output("something unexpected\n", &app),
            DockerError::Other(output) if output == "something unexpected"
        ));
    }
    #[test]
    fn env_values_never_reach_an_error() {
        let app = app(&[("KEY", "s3cret"), ("LONG", "s3cret-longer"), ("EMPTY", "")]);
        let error = DockerError::from_output("bad values s3cret-longer and s3cret", &app);
        assert_eq!(error.to_string(), "docker failed: bad values *** and ***");
    }
}
