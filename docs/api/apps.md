# Apps

An app is a repository, a branch, and how to run it.

## Create an app

`POST /api/apps`

| Field | Default | Description |
|---|---|---|
| `name` | required | 1 to 40 characters: `a-z`, `0-9` and `-`. Can't start or end with `-`. Must be unique |
| `repo_url` | required | An `https://`, `http://`, `ssh://`, `git@` or `file://` address |
| `branch` | `main` | Branch to deploy |
| `dockerfile` | `Dockerfile` | Path inside the repository |
| `container_port` | `8080` | Port the app listens on in its container |
| `env` | `{}` | Environment values for the container |
| `deploy` | `false` | Queue the first deploy right away |

Answers `201` with the app and, if you asked for a deploy, its deployment:

```json
{
  "app": {
    "id": "3f0c8a52-6a0e-4a53-9d0b-5f3d5f0f6f11",
    "name": "hello",
    "repo_url": "https://github.com/you/hello",
    "branch": "main",
    "dockerfile": "Dockerfile",
    "container_port": 80,
    "host_port": 10000,
    "env": {},
    "status": "created",
    "current_deployment": null,
    "created_at": "2026-12-24T18:00:00Z",
    "updated_at": "2026-12-24T18:00:00Z",
    "url": "http://localhost:10000",
    "container": null
  },
  "deployment": null
}
```

tharhosting picks `host_port`: the first free port from `THARHOSTING_APP_PORT_START` up. It stays the same across deploys.

## List and read apps

`GET /api/apps` lists every app. `GET /api/apps/{app}` returns one.

Reading one app also asks Docker for `container`, its live state, such as `running` or `exited`. The list leaves it as `null` to stay fast.

`status` is what tharhosting last recorded, and `container` is what Docker says now. If an app crashed on its own, they can differ.

## Change an app

`PATCH /api/apps/{app}`

Send only the fields to change: `repo_url`, `branch`, `dockerfile`, `container_port` or `env`. `env` replaces all the values, so include the ones you want to keep.

Changes apply on the next deploy, not to the running container.

## Stop and start

![The life of an app](/app-states.svg)

`POST /api/apps/{app}/stop` stops the container and keeps it. `POST /api/apps/{app}/start` starts it again, without building anything.

You can stop an app that is `running`, and start one that is `stopped` or `failed`. An app that has never been deployed successfully answers `409` to both.

## Delete an app

`DELETE /api/apps/{app}` answers `204`. It removes the container, images, checkout, deployments, jobs and logs. This can't be undone.

## Busy apps

Changing, stopping, starting and deleting answer `409` while the app is being deployed. Try again when it finishes.
