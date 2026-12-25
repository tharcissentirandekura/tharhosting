# Deploy Steps

`Deployer::run` in `src/services/deployer.rs` turns a repository into a running container. It stops at the first step that fails.

| Step | What happens | In the log |
|---|---|---|
| 1. Prepare | Clears the app's previous checkout | `==> deploying …` |
| 2. Fetch | Clones the latest commit of the branch | `==> getting the code from github`, `==> commit …` |
| 3. Check | Makes sure the Dockerfile is a real file in the repository | |
| 4. Build | Builds the image | `$ docker build …` and its output |
| 5. Replace | Removes the old container and starts the new one | `==> starting container`, `$ docker run …` |

The worker then adds `==> live at …` and `==> deploy succeeded`, or `==> deploy failed:` with the reason.

## The point of no return

![What a failure means at each step](/deploy-steps.svg)

The order of the steps is deliberate. A missing branch, a wrong Dockerfile path or a broken build is found while the old version is still serving visitors. Only two things can fail after that: a port that's taken, or an image that Docker can't start.

## Why each step is there

- **Prepare** deletes the old checkout. Files that were removed from the repository would otherwise end up in the new image.
- **Fetch** gets only the latest commit, because the build doesn't need the history.
- **Check** follows symlinks. A repository could otherwise point its Dockerfile at a file elsewhere on the server.
- **Build** sends its output straight to the log, so you can follow it live.
- **Replace** removes and starts in one step, because the port can only belong to one container.

## Names

| Thing | Name |
|---|---|
| Image | `tharhosting/<app>:<first 12 characters of the deployment id>` |
| Container | `th-<app>` |
| Label on both | `tharhosting.app=<app id>` |

A retried deployment builds the same tag, so it doesn't leave a second image behind.

## What the Deployer doesn't do

It doesn't use the database or decide what a failure means for the app. It returns a `Release` or a `DeployFailure`, and the worker takes it from there. That keeps `run` readable as a list of steps.

## There is a gap

The old container is removed before the new one starts, because both use the same port. The app is unreachable for a moment, and it stays down if the new container can't start.
