# A. Real zero-downtime: health-check before declaring success

[← back to Next Features](./)

**Concept:** the difference between **liveness** ("the process is running")
and **readiness** ("the process can serve traffic"). `docker.rs`'s
`replace_container` removes the old container, then starts the new one —
`run()` never verifies the new container is actually up before marking the
deployment `Succeeded`. A container that starts but immediately crash-loops
(bad env var, broken build) is currently reported as a successful deploy.

**AWS equivalent:** exactly what an Application Load Balancer (ALB) target-group
health check + Auto Scaling group (ASG) rolling update gives you for free — new instances only receive traffic (and
old ones only get terminated) once they pass a readiness probe. Kubernetes
calls the same idea `livenessProbe`/`readinessProbe`.

## How to build it

- [ ] After `replace_container`, poll `docker inspect` (or hit the app's
      `container_port` internally) until healthy or a timeout elapses
- [ ] On timeout/unhealthy, mark the deployment `Failed` and attempt to
      restart the previous image (needs [Rollback](./rollback) to have
      something to roll back to)
- [ ] Only remove the old container after the new one passes its check —
      closes the no-container gap and makes the README's "no-downtime"
      claim actually hold

## Proposed design (to review)

The steps above are split into parts that can each be merged alone. The first
part makes a deploy **tell the truth**: it only succeeds if the app answers. It
doesn't remove the downtime yet. That needs a proxy, covered in
[Part 3](#part-3-no-downtime).

### The problem

Docker says a container has started as soon as its process exists. That process
can crash a moment later, and nobody looks.

![The same crashing app, today and with a health check](/health-check-timeline.svg)

The new container also runs with `--restart unless-stopped`, so Docker keeps
restarting the broken app forever, while tharhosting says `running`.

### How it works

`Deployer::run` gets one more step, after `replace_container`. A new type,
`HealthChecker`, asks the app for a page until it answers.

![Who talks to whom during a health check](/health-check-sequence.svg)

The `Deployer` still only runs steps, and the worker still saves the result. The
database, the job queue and the API don't change.

### One attempt, step by step

![The decision made on every attempt](/health-check-loop.svg)

| Setting | Value | Why |
|---|---|---|
| Time between attempts | 1 second | Quick apps finish quickly, and one request a second costs nothing |
| Limit for one request | 2 seconds | Without it, an app that accepts the request but never answers would block the loop |
| Limit for the whole check | 60 seconds | Enough for slow starters, such as Java apps. It also limits how long the queue waits |
| Healthy answers needed | 1 | Simple. An app that answers once and then crashes is missed |

**Why is a 404 healthy?** We don't know which pages an app has. An API may have
nothing at `/`, but a 404 still proves it's listening and handling requests. A
500 or above means the app itself is in trouble.

**Why not only ask Docker?** Docker knows the process is running (liveness), not
that it can serve requests (readiness).

**Why not only open a connection to the port?** Docker can accept it on the app's
behalf before the app is listening, so it would pass too early.

**How is a crash noticed?** `docker inspect` gives the state and the restart
count. The state alone isn't enough: an app that restarts every second is often
`running` at the moment we look. A new container starts with 0 restarts, so any
other number means it crashed.

### Which address to call

![Where localhost points in each setup](/health-check-address.svg)

A new setting, `THARHOSTING_HEALTH_HOST`, says where app ports can be reached
from the server itself:

| Setup | Value |
|---|---|
| `cargo run` | `127.0.0.1`, the default |
| Compose on Docker Desktop | `host.docker.internal` |
| Compose on Linux | `host.docker.internal`, plus `extra_hosts: ["host.docker.internal:host-gateway"]` |
| `THARHOSTING_APP_BIND` set to one address | That same address |

With Compose, `THARHOSTING_APP_BIND=127.0.0.1` may make apps unreachable from the
tharhosting container, so test that combination.

`THARHOSTING_PUBLIC_HOST` isn't reused. It's the name visitors use, and it can
point to a proxy or to a name the server can't reach itself.

### When the check fails

1. Copy the container's last 20 log lines to the deploy log, with the app's
   environment values masked.
2. Stop the container, so Docker doesn't keep restarting a broken app. It isn't
   removed, so `docker logs th-<app>` still works.
3. Return a `DeployFailure` with `container_replaced: true`. The worker then marks
   the app `failed`, using the rule it already has.

| Error | Message | Hint |
|---|---|---|
| `Crashed` | the app crashed while starting | The deploy log shows its last output. |
| `NoAnswer` | the app didn't answer on port 80 within 60 seconds | Make sure it listens on `0.0.0.0` and on its `container_port`. |
| `ServerError` | the app answered with an error (503) | The deploy log shows its last output. |

`NoAnswer` will probably be the most common. An app that listens on `127.0.0.1`
inside its container works on a laptop, but can't be reached from outside.

::: warning Masking has a limit
Only values in the app's `env` are masked. If an app prints another secret, such
as a token it created, that ends up in the deploy log.
:::

### The code

A sketch, not compiled yet:

```rust
/** Checks that a new container really answers. */
#[derive(Clone)]
pub struct HealthChecker {
    http: reqwest::Client,
    docker: DockerClient,
    /** Where app ports can be reached from this server. */
    host: String,
}

pub async fn wait_until_healthy(&self, app: &App) -> Result<(), HealthError> {
    const TIME_LIMIT: Duration = Duration::from_secs(60);
    const INTERVAL: Duration = Duration::from_secs(1);

    let deadline = Instant::now() + TIME_LIMIT;
    loop {
        let problem = match self.request(app).await {
            Ok(()) => return Ok(()),
            Err(problem) => problem,
        };
        if self.docker.has_crashed(app).await {
            return Err(HealthError::Crashed);
        }
        if Instant::now() >= deadline {
            return Err(problem);
        }
        tokio::time::sleep(INTERVAL).await;
    }
}
```

The HTTP client needs three settings:

- **A 2 second timeout.** `reqwest` has none by default.
- **No redirects.** A redirect already proves the app answers. Following it would
  let an app send tharhosting to any address, including private ones.
- **No system proxy.** Otherwise `HTTP_PROXY` on the server could send the check
  somewhere else.

| File | Change |
|---|---|
| `src/tools/health.rs` | New: `HealthChecker` and `HealthError`, with `hint()` like the other tools |
| `src/tools/docker/docker.rs` | New: `has_crashed` and `recent_logs`, which masks its output |
| `src/services/deployer.rs` | Call the check, and handle a failure |
| `src/config.rs`, `src/context.rs` | Read the setting and connect the parts |
| Compose files, README, docs | Document and set `THARHOSTING_HEALTH_HOST` |

### What it affects

- **The queue.** One worker runs one deploy at a time, so an app that hangs can
  delay every other app by about a minute. More workers would fix that.
- **Restarts.** If the server stops during a check, the job is retried from the
  beginning, as today. The new container is replaced by an identical one.
- **`start` after a failed check.** If an earlier deploy succeeded, the API allows
  `start` on a `failed` app. That would start the broken container and mark it
  `running`. Part 1 doesn't fix this, but rollback should.
- **Apps that work today can start to fail.** An app that isn't a web server, or
  that needs more than a minute to start, would no longer deploy.

### Tests

| Test | How |
|---|---|
| 200, 302 and 404 are healthy | A small local server returns each one |
| 503 is not | The server always returns 503, and the check ends with `ServerError` |
| A slow start still passes | The server returns 503 twice, then 200 |
| An app that never answers ends in time | The server accepts the request and stays silent |
| Environment values are masked in the app's log lines | Like the existing Docker error test |
| A real crash is noticed | By hand, with an image that exits right away |

The limits are passed in for tests, so they finish in milliseconds.

### Order of work

#### Part 1: tell the truth

- [ ] `HealthChecker` with its tests, not used yet
- [ ] `has_crashed` and `recent_logs` in `DockerClient`
- [ ] The setting, and the new step in the `Deployer`
- [ ] Try it: a good app, a crashing one, and one on the wrong port
- [ ] Try it again with Compose

#### Part 2: settings per app

- [ ] A migration and API field for the path, such as `/health`
- [ ] A way to turn the check off

#### Part 3: no downtime

Two containers can't use the same host port, so the old one has to go first. A
proxy in front of them removes that limit:

![Later: keeping the old version until the new one is healthy](/health-check-proxy.svg)

This is the biggest part, because visitors would connect to the proxy and not to
the app's port. It needs its own design. [Rollback](./rollback) becomes much
simpler with it: the old version is still there until the switch.

### The same ideas on AWS

| Here | On AWS |
|---|---|
| `HealthChecker` | Target group health check |
| 1 second between attempts | `HealthCheckIntervalSeconds` |
| 2 seconds per request | `HealthCheckTimeoutSeconds` |
| 1 healthy answer | `HealthyThresholdCount` |
| Any status below 500 | `Matcher`, the status codes that count as healthy |
| 60 seconds in total | Similar to the health check grace period of an Elastic Container Service (ECS) service |
| Going back automatically | Elastic Container Service (ECS) deployment circuit breaker with rollback |
| The proxy in Part 3 | Application Load Balancer (ALB) with blue/green deploys |

One difference matters. A load balancer keeps checking for as long as the app
runs. This checks only during a deploy, so an app that breaks an hour later isn't
noticed. Checking all the time would be a separate feature.

### Your decisions

Tick the ones you agree with, or write your answer under them.

- [ ] **Add `THARHOSTING_HEALTH_HOST`**, with `127.0.0.1` as the default.
- [ ] **Stop the container when the check fails.** The other choice is to leave it
      running, in case the app was only slow. But then a `failed` app could still
      be serving visitors.
- [ ] **Leave the on/off choice for Part 2.** Until then, every app has to answer
      HTTP. If you host something that doesn't, move this into Part 1.
- [ ] **60 seconds for every app.** Raise it if one of your apps starts slowly.
