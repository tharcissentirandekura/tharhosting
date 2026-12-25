# Environment Variables

tharhosting reads its settings once, at startup. It also loads a `.env` file, but variables that are already set win. An empty value counts as not set.

## Server

| Variable | Default | Description |
|---|---|---|
| `THARHOSTING_HOST` | `127.0.0.1` | Address the API listens on |
| `THARHOSTING_PORT` | `8900` | Port the API listens on |
| `THARHOSTING_DATA` | `data` | Folder for the database, checkouts and logs. These docs use `./.tharhosting`. A relative path starts where you run the server |
| `RUST_LOG` | `info` | How much the server logs |

## Security

| Variable | Default | Description |
|---|---|---|
| `THARHOSTING_TOKEN` | not set | Token required on `/api` requests. If not set, the API is open |
| `THARHOSTING_WEBHOOK_SECRET` | not set | Secret GitHub signs webhooks with. If not set, signatures aren't checked |

## Apps

| Variable | Default | Description |
|---|---|---|
| `THARHOSTING_APP_PORT_START` | `10000` | First host port given to an app |
| `THARHOSTING_APP_BIND` | `0.0.0.0` | Address app ports are published on |
| `THARHOSTING_PUBLIC_HOST` | `localhost` | Host name used in app URLs |

::: tip
With the default `THARHOSTING_APP_BIND`, other machines on your network can reach your apps. On a laptop, use `127.0.0.1`.
:::

## GitHub App

Set both or neither. With only one, the server won't start. See [Private Repositories](/guides/private-repositories).

| Variable | Default | Description |
|---|---|---|
| `THARHOSTING_GITHUB_APP_ID` | not set | The App's client ID |
| `THARHOSTING_GITHUB_APP_KEY_PATH` | not set | Path to the App's private key (`.pem`) |

## Tools

| Variable | Default | Description |
|---|---|---|
| `THARHOSTING_GIT` | `git` | The `git` program to run |
| `THARHOSTING_DOCKER` | `docker` | The `docker` program to run |
