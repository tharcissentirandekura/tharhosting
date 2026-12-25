# Overview

tharhosting is a small platform-as-a-service you run on your own server. Point it at a git repository with a `Dockerfile`, and it clones the code, builds an image and runs it as a container on its own port. Connect a GitHub webhook and it redeploys on every push.

![From a repository to a running app](/overview.svg)

It's written in Rust, and it exists for two reasons:

- To host apps on one machine without a cloud account.
- To learn how hosting platforms work inside, by building the parts instead of renting them.

Guiding principles:

- **Self-contained.** One binary, one SQLite file and one data folder. It needs only `git` and Docker.
- **Durable.** A deploy is saved before it runs, so a crash doesn't lose it.
- **Honest errors.** A failed deploy says what went wrong and, when possible, what to do about it.
- **Safe with secrets.** Tokens and environment values stay out of logs and error messages.

## What it does today

- Registers apps, and gives each one a port on the host.
- Builds and runs them from public or private repositories.
- Queues deploys, and retries the ones a restart interrupted.
- Keeps a history and a log for every deploy.
- Starts, stops and deletes apps.

## What it doesn't do yet

- Check that a new version is healthy before calling the deploy a success.
- Swap versions without a gap: the old container is removed before the new one starts.
- Roll back, clean up old images, or limit an app's memory and CPU.
- Encrypt environment values. They are stored as plain text in SQLite.

These are covered in [Planning](/planning), which is kept apart from the documentation.

## Documentation

These pages describe what the code does now. After the guides, there is one section per module in `src/`, so a page is easy to match to its code.

- New here? Read [Getting Started](/getting-started).
- Using the API? See the [API reference](/api/).
- Changing the code? Start with [Architecture](/architecture), then [Best Practices](/best-practices).
