# C. Image and build directory cleanup

[← back to Next Features](./)

**Concept:** retention policy / garbage collection — unbounded history is
unbounded disk cost. Every deploy builds
`tharhosting/<name>:<deploy-id>` and clones into `data/builds/<app-id>`;
nothing currently removes old images or stale build directories.

**AWS equivalent:** Elastic Container Registry (ECR) lifecycle policies (expire
images past count N or age N days) — the exact same keep-last-N tradeoff, just
managed for you.

## How to build it

- [ ] After a successful deploy, prune images for that app older than the
      last N (keep enough for rollback — see [Rollback](./rollback))
- [ ] Clear or reuse the build directory per deploy instead of leaving one
      per deploy-id on disk
- [ ] Add this as a step in the existing deploy flow, not a separate cron —
      keeps behavior visible in the deploy logs

## Proposed design (to review)

**One step is already done.** Checkouts moved to `checkouts/<app id>/`. There's
one per app, and each deploy replaces it, so they don't pile up. Images do.

### Which images to keep

![Which images to keep, with N = 3](/cleanup-keep.svg)

1. Always keep the image that's running.
2. Keep the newest images that worked, until there are N.
3. Remove every other image with this app's label.

Two details matter:

- **Count images, not deployments.** After a [rollback](./rollback), two deployments
  share one image. Counting deployments would keep fewer versions than intended.
- **Start from Docker's list, not the database.** If an image was built but its
  container didn't start, the database doesn't have its name. The label
  `tharhosting.app=<app id>` finds it anyway.

### When to do it

In the worker, after the new container has started and before the log says
`==> deploy succeeded`. The app's permit is still held, so nothing else can
start an image while it's being removed. This also keeps it visible in the deploy
log, as you wanted.

```
==> live at http://localhost:10000
==> removed 2 old images, kept 3
==> deploy succeeded
```

**A failed cleanup must never fail the deploy.** The app is already live. Write
the problem to the log and carry on. The next deploy tries again.

**Use `docker rmi` without `-f`.** Docker then refuses to remove an image that a
container uses. If the rules above ever have a bug, that saves the running app.

### How much space it really frees

![Images share layers](/cleanup-layers.svg)

An image is a stack of layers, and equal layers are stored once. `docker images`
shows the full size of each image, so adding them up gives far too much. Use
`docker system df` for the real numbers.

The **build cache** is often the biggest part, and this feature doesn't touch it.
`docker builder prune` clears it, but for everything on the machine, not only
tharhosting. That should stay something you run by hand.

### Tests

The rule is a function with no Docker in it: images and deployments in, images to
remove out. That makes the difficult cases easy to test:

- Fewer than N images: remove nothing
- The running image is old, because of a rollback: keep it
- Two deployments with the same image count once
- An image the database doesn't know is removed

### Your decisions

- [ ] **N = 3**, the same for every app. More gives more versions to go back to,
      and uses more disk.
- [ ] **Build it after rollback**, so N is chosen knowing what rollback needs.
