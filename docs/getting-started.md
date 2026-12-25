# Getting Started

This guide takes you from a fresh clone to a running app.

## Requirements

- Rust, with support for the 2024 edition
- `git`
- Docker, running

## Start the server

```bash
git clone https://github.com/tharcissentirandekura/tharhosting.git
cd tharhosting
export THARHOSTING_TOKEN=$(openssl rand -hex 32)
export THARHOSTING_DATA=./.tharhosting
cargo run
```

The API listens on `http://127.0.0.1:8900`. Check that it's up:

```bash
curl localhost:8900/health
# {"ok":true}
```

On first start it creates the `.tharhosting/` folder with the database, checkouts and logs. Settings can also go in a `.env` file next to `Cargo.toml`. See [Environment Variables](/env).

::: warning
Without `THARHOSTING_TOKEN`, anyone who can reach the API can control your apps.
:::

## Deploy an app

Your repository needs a `Dockerfile`. The [example app](https://github.com/tharcissentirandekura/hello-tharhosting) is a small one to try. It serves on port 80, so say so:

```bash
curl -X POST localhost:8900/api/apps \
  -H "Authorization: Bearer $THARHOSTING_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "name": "hello",
    "repo_url": "https://github.com/tharcissentirandekura/hello-tharhosting",
    "container_port": 80,
    "deploy": true
  }'
```

The response has the new `app`, including its `url`, and the `deployment` that was queued.

## Watch it deploy

The deploy runs in the background. Use the deployment's `id` from the response:

```bash
# status goes from queued to building, then succeeded or failed
curl -H "Authorization: Bearer $THARHOSTING_TOKEN" \
  localhost:8900/api/deployments/<id>

# the build output
curl -H "Authorization: Bearer $THARHOSTING_TOKEN" \
  localhost:8900/api/deployments/<id>/logs
```

When the log ends with `==> deploy succeeded`, open the app's `url`.

## Next steps

- [Prepare your own app](/guides/preparing-an-app)
- [Deploy from a private repository](/guides/private-repositories)
- [Redeploy on every push](/guides/deploying-on-push)
