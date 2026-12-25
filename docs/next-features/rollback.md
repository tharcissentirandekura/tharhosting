# B. Rollback to a previous deployment

[← back to Next Features](./)

**Concept:** you can only roll back to something you deliberately kept
addressable — the same reason immutable, versioned artifacts (Docker tags,
Git SHAs, Amazon Machine Images (AMIs)) exist. Deployment history already exists
(`GET /api/apps/:id/deployments`), but nothing lets you redeploy a prior
image; a bad deploy can currently only be fixed by pushing a new commit.

**AWS equivalent:** CodeDeploy's rollback-on-failure, or just redeploying a
previous task definition revision in Elastic Container Service (ECS) — both
work because the old, known-good artifact was never thrown away.

## How to build it

- [ ] Keep the last N built images per app instead of only the current one
- [ ] Add `POST /api/deployments/:id/rollback` — looks up that deployment's
      image tag and runs `replace_container` with it directly, skipping
      clone/build
- [ ] Record rollback deployments with their own `Trigger` variant so
      history shows they weren't a normal push/manual deploy

## Proposed design (to review)

![A deploy and a rollback](/rollback-steps.svg)

A rollback goes through the same queue as a deploy. It gets the same permit, log,
retry after a restart and result handling for free. Only the first steps differ.

### History is never rewritten

![Rolling back adds to the history](/rollback-history.svg)

Rolling back creates a **new** deployment that points to the old one. Changing the
old one instead would lose the fact that something went wrong in between.

### What to store

One new column on `deployments`:

```sql
ALTER TABLE deployments ADD COLUMN rollback_of BLOB REFERENCES deployments(id);
```

If it's set, the worker uses that deployment's image and commit, and skips
fetching and building.

**A change from the list above:** I'd leave `Trigger` alone. The table only allows
`manual` and `webhook`, and SQLite can't change that rule without building the
table again, while `apps` and `jobs` point at it. `rollback_of` already shows
that it was a rollback, and also of which deployment.

### The API

`POST /api/deployments/{id}/rollback` answers `202` with the new deployment.

| Situation | Answer |
|---|---|
| No such deployment | `404` |
| It never succeeded | `409`, there's no working version to go back to |
| Another operation is running on the app | `409`, as for a deploy |
| Its image was removed | Accepted, then fails with a clear message before the container is touched |

The image is checked when the job runs, not only when it's requested. It could
be removed while the job waits.

### What a rollback doesn't bring back

- **Settings.** `env` and `container_port` aren't saved per deployment, so the old
  image runs with today's settings. If a changed setting caused the problem, a
  rollback won't fix it.
- **Data.** If the new version changed the app's own database, the old code may not
  understand it. Hosting platforms can't solve this for you. The usual advice is to
  make database changes that both versions can live with.
- **The branch.** The next push deploys the newest code again, with the bug if it's
  still there.

### Automatic rollback

With the [health check](./health-check), a failed deploy could go back by itself:

1. The check fails, and the deployment is marked `failed`.
2. If the app has a `current_deployment`, start its image again.
3. If that fails too, stop there. **Never roll back a rollback**, or two broken
   versions would take turns forever.

### Tests

- A rollback creates a new deployment and leaves the old one as it was
- It never calls git or `docker build`
- One that never succeeded is refused with `409`
- A missing image fails and leaves the running container alone

### Your decisions

- [ ] **`rollback_of` instead of a new trigger.**
- [ ] **Use today's settings.** The other choice is to save `env` with every
      deployment. That makes rollbacks exact, but stores more copies of secrets.
- [ ] **Manual first, automatic later**, once the health check is trusted.
