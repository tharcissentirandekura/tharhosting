# Overview

The API is JSON over HTTP. `GET /api` lists every route, so a client can discover it.

## Authentication

When `THARHOSTING_TOKEN` is set, send it with every `/api` request:

```
Authorization: Bearer <token>
```

These need no token: `/`, `/health` and `/api/health` for health checks, and [`/webhooks/github`](/api/webhook), which checks a signature instead.

## Routes

| Method | Path | Description |
|---|---|---|
| `GET` | `/api` | List every route |
| `GET` `POST` | `/api/apps` | [List or create apps](/api/apps) |
| `GET` `PATCH` `DELETE` | `/api/apps/{app}` | [Read, change or delete an app](/api/apps) |
| `POST` | `/api/apps/{app}/deploy` | [Deploy an app](/api/deployments#deploy-an-app) |
| `POST` | `/api/apps/{app}/stop` | [Stop an app](/api/apps#stop-and-start) |
| `POST` | `/api/apps/{app}/start` | [Start an app](/api/apps#stop-and-start) |
| `GET` | `/api/apps/{app}/deployments` | [List an app's deployments](/api/deployments) |
| `GET` | `/api/apps/{app}/jobs` | [List an app's jobs](/api/jobs) |
| `GET` | `/api/deployments/{id}` | [Read a deployment](/api/deployments) |
| `GET` | `/api/deployments/{id}/logs` | [Read a deploy log](/api/deployments#read-the-log) |
| `GET` | `/api/jobs` | [List jobs](/api/jobs) |
| `GET` | `/api/jobs/{id}` | [Read a job](/api/jobs) |

`{app}` is an app's name or its id.

## Errors

An error has a message:

```json
{ "error": "app not found" }
```

| Status | Meaning |
|---|---|
| `400` | A value isn't valid, such as an app name with capitals |
| `401` | The token or webhook signature is missing or wrong |
| `404` | No such app, deployment or job. A malformed id counts as not found |
| `409` | Not possible right now: the name is taken, or the app is busy or in the wrong state |
| `422` | The JSON is missing a required field or has the wrong type |
| `500` | Something failed on the server. The server log has the details |

When the request itself can't be read, the body is plain text instead of JSON. That covers `422`, broken JSON and unknown filter values.

## How a request is handled

![The way of a request](/request-path.svg)

- **Logging is outermost**, so refused requests are logged too.
- **The token is compared in constant time**, so the time an answer takes doesn't reveal how much of a guess was right.
- **Handlers have no rules in them.** They turn JSON into a call to a service, and the answer back into JSON.

An `AppError` becomes the response in one place, `src/api/error.rs`. A new kind of error only has to be mapped there.

## Where the code is

| Path | Contents |
|---|---|
| `src/api/routes/` | The router and the handlers |
| `src/api/dto/` | The shapes of the data clients send and receive |
| `src/api/auth.rs` | The token check |
| `src/api/error.rs` | `AppError`, and how it becomes a response |
| `src/api/webhook.rs` | The GitHub webhook |

To add a route, write the handler, add it to the router in `routes/mod.rs`, and add it to the list in `routes/index.rs`. A test checks that everything on the list exists, but not that the list is complete.
