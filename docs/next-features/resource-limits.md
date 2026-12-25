# D. Per-app resource limits

[← back to Next Features](./)

**Concept:** multi-tenant resource isolation. `replace_container` runs
containers with no `--memory`/`--cpus` flags — on a host running several
apps, one runaway container can starve the others.

**AWS equivalent:** Elastic Container Service (ECS) task CPU/memory sizing, which
under the hood is just... Linux control groups (cgroups). This is a good one to
know cold for an AWS Solutions Architect (SA) interview: ECS/Fargate task sizing *is* cgroups with a managed control
plane on top, not a different mechanism.

## How to build it

- [ ] Add optional `memory_limit`/`cpu_limit` fields to `App`
- [ ] Pass `--memory`/`--cpus` to `docker run` when set; no limit by
      default to preserve current behavior
- [ ] Surface current usage via `docker stats` in the app detail response

## Proposed design (to review)

![One server with 4 GB of memory](/limits-host.svg)

The problem isn't only that a broken app stops working. It's that it takes the
others with it. A limit keeps the damage inside one app.

### Memory and CPU behave differently

![What happens at the limit](/limits-exceeded.svg)

| Flag | Meaning |
|---|---|
| `--memory 512m` | At most 512 MB |
| `--memory-swap 512m` | The same number again, so the app can't use swap on top. Without it, Docker allows as much swap as memory |
| `--cpus 0.5` | At most half of one processor core |
| `--pids-limit 256` | At most 256 processes, so an app can't start them without end |

Linux enforces all of these with control groups (cgroups). Docker only writes the
numbers down.

### What to store

| Field | Example | Why this form |
|---|---|---|
| `memory_mb` | `512` | A number is easier to check and compare than text like `"512m"` |
| `cpu_millis` | `500` | Thousandths of a core, so no decimals. 500 is half a core |

Both are empty by default, meaning no limit, as in your notes. Adding empty
columns is a simple migration.

**One trap:** in `PATCH`, a missing field means "leave it as it is", so a limit
could be set but never removed. Let `0` mean "no limit".

### Telling the user

A killed app looks like a crash, and its own log often says nothing. Docker knows
the reason:

```bash
docker inspect -f '{{.State.OOMKilled}}' th-<app>
```

The [health check](./health-check) can use it to say "the app ran out of memory (limit 512 MB)"
instead of "the app crashed".

### What this doesn't cover

- **Builds.** `docker build` isn't limited by these flags, and builds are often the
  heaviest thing on the server. One worker at least means one build at a time.
- **Disk.** An app can still fill the disk with files or logs.
- **Promises.** A limit is a maximum, not a reservation. Ten apps with 512 MB each
  can still ask for more than a 4 GB server has.

### Usage

**A change from the list above:** I'd add `GET /api/apps/{app}/stats` and leave the
app detail as it is. `docker stats` needs a second or two to measure, and every
read of an app would have to wait for it.

### On AWS

| Here | Elastic Container Service (ECS) |
|---|---|
| `cpu_millis: 500` | 512 CPU units. 1024 is one virtual CPU |
| `memory_mb` | `memory`, the hard limit. Going over it kills the container |
| Not planned | `memoryReservation`, the amount kept free for the container |

### Tests

- The right flags are passed when limits are set, and none when they aren't
- `0` removes a limit, and a missing field leaves it
- By hand: an app that uses too much memory is killed, and the others keep running

### Your decisions

- [ ] **No limit by default.** The other choice is a default for the whole server.
      It's safer, but could break apps that work today.
- [ ] **A separate `stats` endpoint.**
