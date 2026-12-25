# F. Background job queue (formalizes the deploy worker)

[← back to Next Features](./)

**Status: built.** `POST /api/apps/{app}/deploy` saves the deployment and its
job in one transaction and returns. `JobWorker` (`src/worker.rs`) claims jobs
one at a time, runs them with the `Deployer`, and saves the result on the job,
deployment and app together. See [what's left](#what-s-left) below.

**Concept:** decoupling *accepting* work from *doing* work. The API should
only need to durably record "a deploy was requested" and return — not hold a
connection or an in-process future alive for the whole build+run cycle. This
is also what `src/db/repo/jobs.rs` is for.

**AWS equivalent:** Simple Queue Service (SQS: durable queue, visibility timeout,
dead-letter queue after N failed attempts) + a worker fleet (an Auto Scaling
group (ASG) of Elastic Compute Cloud (EC2) instances, Elastic Container Service
(ECS) tasks, or Lambda) pulling from it. The two hard problems you'll run into here —
**at-least-once delivery** (a worker can crash mid-job; the job must be safe
to retry) and **idempotency** (retrying "build and swap" shouldn't double-run
side effects) — are the same two problems SQS-based architectures are
designed around.

## How it works

![How jobs move through the queue](/job-queue.svg)

![The life of a job](/job-states.svg)

The details are in the documentation: [the worker](/worker/),
[failures and restarts](/worker/failures-and-restarts) and [the API](/api/jobs).

## How it was built

- [x] Finish `JobRepository` (fix the compile errors listed in
      [Dec 12 Architecture Review](../dec-12-review))
- [x] Add job states and an `attempts` counter. The states are `queued`,
      `claimed`, `running`, `finished` and `failed`
- [x] Add a `JobService`. It only reads jobs for the API; running them and
      recording the result is `JobWorker`'s work
- [x] Add a worker loop (tokio task spawned from `main.rs`)
      that polls for `queued` jobs, claims one (update `status=claimed`
      atomically so two workers can't claim the same job — this is the
      "visibility timeout" problem in miniature), and dispatches it
- [x] Route `DeploymentService::deploy()` through the queue instead of its
      direct `tokio::spawn`, so deploys are durable and retryable instead of
      fire-and-forget
- [x] Add `GET /api/jobs/{id}` and `GET /api/jobs`, plus
      `GET /api/apps/{app}/jobs`
- [x] Retry after a restart: interrupted jobs go back in the queue, and fail
      after 3 attempts

## What's left

- [ ] Accept a deploy while the same app is already deploying. It gets a
      `409` today, so a push that arrives mid-deploy is dropped
- [ ] Shut down gracefully: finish the running job, or put it back without
      using up an attempt
- [ ] Cancel a job that is still queued
- [ ] Don't let one busy app hold up the others: there is one worker, and it
      waits for that app before taking the next job

The last one is called **head-of-line blocking**:

![One busy app holds up the others](/queue-blocking.svg)

A second worker helps, because claiming is already safe with several. It doesn't
solve it completely: two busy apps would block two workers. The full fix is to
claim only jobs whose app is free. On AWS, message groups in a first-in-first-out
(FIFO) Simple Queue Service (SQS) queue do this: order is kept per app, and one
app doesn't block another.
