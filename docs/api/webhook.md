# GitHub Webhook

`POST /webhooks/github` receives GitHub's push events. To set it up, see [Deploying on Push](/guides/deploying-on-push).

![What happens to a webhook](/webhook-flow.svg)

## Signature

When `THARHOSTING_WEBHOOK_SECRET` is set, the `X-Hub-Signature-256` header must match an HMAC-SHA256 of the body. Otherwise the answer is `401`. This route doesn't use the API token.

## Responses

A push answers `200` with what it started:

```json
{
  "ok": true,
  "deployed": [{ "app": "hello", "deployment": "0b8f2a9e-8f55-4c0e-9a43-6f7f0b6c1d22" }],
  "skipped": [{ "app": "hello-staging", "reason": "another operation is in progress" }]
}
```

| Event | Response |
|---|---|
| Push to a branch | `deployed` and `skipped`, which are empty if no app matches |
| `ping` | `"pong": true` |
| Tag push, or a deleted branch | `"ignored"` with the reason |
| Any other event | `"ignored"` with the event's name |

A busy app is reported in `skipped`, not as an error, so the other matching apps still deploy.

## Why it answers 200 for a skipped app

GitHub marks any other answer as a failed delivery. Nothing failed here: the message arrived and was understood. The response body says what was done with it.

## Things to know

- **The answer comes before the build.** GitHub waits only a few seconds for one, so the webhook just queues the deploy.
- **The same delivery can arrive twice**, for example if you press **Redeliver**. It queues another deploy, which builds the branch again.
- **The newest code is deployed, not the pushed commit.** The deploy clones whatever is at the top of the branch when it runs.
