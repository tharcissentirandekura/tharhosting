# Overview

The worker runs deploys in the background. `main.rs` starts one when the server starts, and it handles one job at a time.

## The loop

![What the worker does, forever](/worker-loop.svg)

1. Claim the oldest queued job. If there is none, wait a second and look again.
2. Wait until no other operation is using the app, then take its permit.
3. Mark the job `running` and the deployment `building`.
4. Open the deploy log and run the `Deployer`.
5. Save the result, then release the permit.

If the database fails, the worker waits five seconds before trying again.

## Claiming a job

Finding and claiming are one statement, so a job can't be claimed twice:

```sql
UPDATE jobs SET status = 'claimed', claimed_at = ?, attempts = attempts + 1
WHERE seq = (SELECT seq FROM jobs WHERE status = 'queued' ORDER BY seq LIMIT 1)
RETURNING …
```

Two separate statements, "find" and then "claim", would leave a gap in which a second worker could find the same job.

Jobs run in the order they were queued. `seq` decides, not `created_at`: two jobs can have the same time, but never the same number.

## Why check the status twice

The worker marks the job `running` only if it's still `claimed`, and the deployment `building` only if it's still `queued`. Normally both are true. If not, something else has already finished that work, and running it again would be wrong. The worker skips it.

## Saving the result

The job, the deployment and the app are updated in one transaction. You never see a finished job with a deployment that is still building.

## Limits

- **One deploy at a time.** While one app builds, the others wait.
- **A busy app holds up the queue.** The worker waits for that app instead of moving on to the next job.

The [job queue plan](/next-features/job-queue#what-s-left) lists what could improve this.
