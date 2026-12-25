# Next Features — Suggestions

My own suggestions, grounded in gaps found while reading the deploy pipeline
(`services/deployments.rs`, `tools/docker.rs`, `db/model.rs`), not derived
from the project's open GitHub issues. Framed as a learning roadmap: each
piece maps to a real distributed-systems/system-design concept, and to the
managed AWS service that solves the same problem at scale — useful both for
understanding *why* real platforms are built the way they are, and as AWS
Solutions Architect interview vocabulary.

## Current architecture

![Current architecture](/architecture-current.svg)

Deploys go through a durable job queue in SQLite, run by one background
worker (the diagram above still shows the version before the queue). There is
no health check before declaring success, no resource limits, no image
cleanup, and secrets sit in SQLite as plaintext JSON.

## Target architecture

![Target architecture with AWS equivalents](/architecture-target.svg)

Each feature page below corresponds to one box/annotation in this diagram.

## Features

- [F. Background job queue](./job-queue) — **built**; formalizes the deploy
  worker
- [A. Health-check before declaring success](./health-check) — real
  zero-downtime deploys
- [B. Rollback to a previous deployment](./rollback)
- [C. Image and build directory cleanup](./image-cleanup)
- [D. Per-app resource limits](./resource-limits)
- [E. Secrets at rest](./secrets) — env vars are currently plaintext

## Suggested order

1. **[Job queue](./job-queue) (F)** — **done**. The foundational piece; health checks
   and rollback both read more naturally once work goes through a
   queue/worker model.
2. **[Health-check gate](./health-check) (A)** — fixes a correctness gap in
   the core deploy path.
3. **[Rollback](./rollback) (B)** — natural follow-on once A proves a
   deploy is actually healthy; also the main practical use for keeping old
   images.
4. **[Image/build cleanup](./image-cleanup) (C)** — do alongside B, since B
   decides how many old images need to stick around.
5. **[Resource limits](./resource-limits) (D)** — independent, do whenever.
6. **[Secrets-at-rest hardening](./secrets) (E)** — lowest urgency, revisit
   before any multi-user/shared-host usage.
