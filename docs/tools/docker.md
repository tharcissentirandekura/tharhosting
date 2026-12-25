# Docker

`DockerClient` has a method for each thing tharhosting does with Docker.

| Method | Command |
|---|---|
| `build` | `docker build` |
| `replace_container` | `docker rm -f`, then `docker run` |
| `start`, `stop` | `docker start`, `docker stop` |
| `remove_container` | `docker rm -f` |
| `remove_images` | `docker rmi -f`, for every image with the app's label |
| `container_state` | `docker inspect` |

## How containers run

![From a visitor to the app](/ports.svg)

- With `--restart unless-stopped`, so they come back after a crash or a reboot.
- With the app's port published on `THARHOSTING_APP_BIND`.
- With `PORT` set, unless the app sets its own.

**Why remove by name and ignore the result?** On a first deploy there's nothing to remove, and that's fine. If removing really failed, `docker run` fails next because the name is taken, and that error is reported.

**What isn't limited.** Containers have no memory or CPU limits yet, so one app can slow down all the others. See the [plan](/next-features/resource-limits).

## Output

Build output goes straight to the deploy log as it happens. The output of `docker run` is captured first, so environment values can be replaced with `***` before anything is written.

The masking is a plain text replacement. A very short value, such as `1`, also hides unrelated `1`s in Docker's output.

## Errors

| Error | Meaning |
|---|---|
| `BuildFailed` | The build failed. The deploy log shows why |
| `PortInUse` | Something else is using the app's port |
| `NotRunning` | Docker isn't running |
| `Io` | `docker` couldn't be started |
| `Other` | Anything else, with Docker's own output |

There is deliberately no automatic conversion from `DockerError` to a deploy failure. Each step has to say whether the old container was already gone, because that decides [what happens to the app](/worker/failures-and-restarts).
