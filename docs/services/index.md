# Overview

Services are what the API can do, without any HTTP in them. Handlers call them and turn the answer into a response.

| Service | What it does |
|---|---|
| `AppService` | Creates, changes, starts, stops and deletes apps |
| `DeploymentService` | Queues deployments, and reads their status and logs |
| `JobService` | Reads the job queue |
| `Deployer` | Runs the [steps of a deploy](/worker/deploy-steps). Only the worker uses it |
| `AppOperationCoordinator` | Lets one operation at a time touch an app |

`AppContext` in `src/context.rs` creates them and gives handlers access.

## One operation per app

![One operation per app](/permits.svg)

Two operations on the same app could undo each other, such as deleting it halfway through a deploy. So each one first takes the app's permit:

```rust
let _permit = self
    .operations
    .try_acquire(app_id)
    .ok_or_else(|| AppError::Conflict("another operation is in progress".into()))?;
```

The permit is released when the variable goes out of scope, even after an error. Services give up with a `409` if the app is busy, while the worker waits its turn.

**Why does the worker wait when the API doesn't?** Someone is waiting for the API, so a quick "try later" is more useful than a request that hangs for minutes. Nobody waits for the worker, and its job has already been promised.

**Why not lock in the database?** One process runs everything, so memory is enough and nothing is left locked after a crash. With several servers, this would have to move to the database.

The API and the worker must share one coordinator, or the permits protect nothing. `AppContext` takes care of that.

## Accepting a deploy

`DeploymentService::deploy` never builds anything. It takes the permit just long enough to save the deployment and its job, then returns. The [worker](/worker/) does the rest.

## Adding an operation

1. Take the permit first, then load the app again. It may have changed while you were waiting.
2. Check the rule in `domain`, so a wrong state is refused before Docker is called.
3. Call the tool, then save the new status.

Saving comes last, so the database never claims something that Docker refused to do. If saving fails, Docker and the database disagree until the next deploy, start or stop.
