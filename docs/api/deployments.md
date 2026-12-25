# Deployments

A deployment is one attempt to build and run an app.

## Deploy an app

`POST /api/apps/{app}/deploy`

Answers `202` with a `queued` deployment, before anything is built. Read the deployment to find out how it ends.

Several deploys of the same app can wait in the queue. Once one of them is running, a new request gets `409` until it finishes.

## Read a deployment

`GET /api/deployments/{id}`

```json
{
  "id": "0b8f2a9e-8f55-4c0e-9a43-6f7f0b6c1d22",
  "app_id": "3f0c8a52-6a0e-4a53-9d0b-5f3d5f0f6f11",
  "status": "succeeded",
  "trigger": "manual",
  "commit": "7e802e1cc289630edd36b592a6499cb3f6eaf4a3",
  "image": "tharhosting/hello:0b8f2a9e8f55",
  "error": null,
  "created_at": "2026-12-24T18:00:00Z",
  "finished_at": "2026-12-24T18:00:21Z"
}
```

| Status | Meaning |
|---|---|
| `queued` | Waiting for the worker |
| `building` | Being cloned, built or started |
| `succeeded` | The new container was started |
| `failed` | It didn't finish. `error` says why |

`trigger` is `manual` for the API and `webhook` for a push.

::: tip
`succeeded` means Docker started the container. It doesn't mean the app inside is healthy.
:::

`GET /api/apps/{app}/deployments` lists an app's deployments, newest first.

## Read the log

![Following a log while the app builds](/log-follow.svg)

`GET /api/deployments/{id}/logs` returns plain text: the steps, the build output and the result.

To follow a running deploy, ask only for what's new. Two response headers help:

| Header | Meaning |
|---|---|
| `X-Log-Offset` | Pass it as `?offset=` next time |
| `X-Deploy-Done` | `true` once the deployment has finished |

```bash
curl -i "localhost:8900/api/deployments/<id>/logs?offset=2048"
```

A script that follows a deploy to the end:

```bash
id=<deployment id>; offset=0
while true; do
  curl -s -D /tmp/headers -H "Authorization: Bearer $THARHOSTING_TOKEN" \
    "localhost:8900/api/deployments/$id/logs?offset=$offset"
  offset=$(awk 'tolower($1)=="x-log-offset:" {print $2+0}' /tmp/headers)
  grep -qi '^x-deploy-done: true' /tmp/headers && break
  sleep 1
done
```

Asking repeatedly is simpler than keeping a connection open. It works through any proxy, and a client that loses its connection continues from its last offset.

If a restart interrupted the deploy, the log has both attempts, one after the other.
