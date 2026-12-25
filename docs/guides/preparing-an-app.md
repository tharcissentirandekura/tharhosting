# Preparing an App

An app needs a git repository that tharhosting can clone, with a `Dockerfile` in it.

## The Dockerfile

By default it's the file named `Dockerfile` at the root of the repository. To use another one, set `dockerfile` to its path, such as `docker/Dockerfile.prod`. It must be a real file inside the repository. The build always uses the repository root as its context.

## The port

![From a visitor to the app](/ports.svg)

Your app has to listen on the port in `container_port`, which is `8080` unless you change it. tharhosting also passes it in as `PORT`, so an app that reads `PORT` works without extra setup:

```js
app.listen(process.env.PORT)
```

If your image uses a fixed port, set `container_port` to match. The nginx image, for example, needs `80`.

Listen on `0.0.0.0` inside the container. An app that listens only on `127.0.0.1` can't be reached from outside it.

## Environment values

Set them in `env` when you create or update the app. They reach the container when it starts, so a change applies on the next deploy. If you set `PORT` yourself, yours is used.

::: warning
Environment values are stored as plain text, and the API returns them with the app. Protect the API with a token.
:::

## Data

A deploy replaces the container, so files written inside it are lost. Volumes aren't supported yet. Keep data in an external database or storage service.

## An example

A small Node app that follows all of this:

```dockerfile
FROM node:22-alpine
WORKDIR /app
COPY package*.json ./
RUN npm ci --omit=dev
COPY . .
CMD ["node", "server.js"]
```

`package.json` is copied before the rest, so Docker reuses the installed packages when only your code changes. That makes most deploys much quicker.

Add a `.dockerignore` with at least `node_modules` and `.git`. It keeps them out of the image.

## When it deploys but doesn't open

`succeeded` only means that the container started. Look at it directly on the server:

```bash
docker ps -a --filter name=th-<app>   # is it running, or restarting?
docker logs th-<app>                  # what does it say?
```

| You see | Likely cause |
|---|---|
| `Restarting` | The app crashes at startup, often because of a missing environment value |
| Running, but the connection is refused or reset | It listens on another port, or only on `127.0.0.1` |
| Running, with errors from the app | The app itself. Its log should say more |
