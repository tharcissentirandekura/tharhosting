# Deploying on Push

With a webhook, a push to an app's branch deploys it.

## Set it up

GitHub has to be able to reach your server. On a laptop, that takes a tunnel such as ngrok or Cloudflare Tunnel.

1. Pick a secret and set `THARHOSTING_WEBHOOK_SECRET` to it, then restart the server.
2. In the GitHub repository, go to **Settings → Webhooks → Add webhook**.
3. Set the payload URL to `https://<your-server>/webhooks/github`.
4. Set the content type to `application/json`.
5. Enter the same secret, and choose only the push event.

GitHub sends a ping right away, and tharhosting answers `{"ok":true,"pong":true}`.

::: warning
Without a secret, anyone who finds the URL can trigger deploys.
:::

## What gets deployed

![What happens to a webhook](/webhook-flow.svg)

Every app whose repository and branch match the push. The form of the repository URL doesn't matter: `https://github.com/you/site.git` and `git@github.com:you/site` are the same repository.

Pushing a tag or deleting a branch does nothing.

## Pushing during a deploy

If a deploy of the app is already running, the push is skipped and not queued for later. GitHub's delivery page shows it under `skipped`. Deploy by hand once the running one finishes, or push again.

## When nothing happens

Look at **Settings → Webhooks → Recent Deliveries** in the GitHub repository. It shows every message and tharhosting's answer.

| You see | Do this |
|---|---|
| No answer, or a timeout | GitHub can't reach your server. Check the URL and the tunnel |
| `401` | The two secrets differ. Restart the server after changing yours |
| `ignored` | It was a tag, a deleted branch or an event other than a push |
| `deployed` and `skipped` are both empty | No app has this repository and branch. Compare with `GET /api/apps` |
| The app is in `skipped` | It was being deployed. Deploy again when it's done |
