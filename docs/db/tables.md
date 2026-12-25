# Tables

## apps

One row per app: its settings, `host_port`, `status` and `current_deployment`. `name` and `host_port` are unique. `env` holds the environment values as JSON text.

| Status | Meaning |
|---|---|
| `created` | Never deployed |
| `deploying` | A deploy is queued or running |
| `running` | The last deploy or start worked |
| `stopped` | Stopped through the API |
| `failed` | The last deploy failed, and the app couldn't be put back [as it was](/worker/failures-and-restarts) |

`current_deployment` is the last deployment that succeeded.

## deployments

One row per attempt to deploy: `status`, `trigger`, `commit`, `image` and `error`. Its status goes from `queued` to `building`, then to `succeeded` or `failed`.

## jobs

The queue. Each row belongs to one deployment.

| Column | Description |
|---|---|
| `seq` | Counts up with every job. Decides the order |
| `status` | `queued`, `claimed`, `running`, `finished` or `failed` |
| `previous_status` | The app's status before the deploy |
| `attempts` | How many times the job has been claimed |
| `error` | Why it failed |

## How they connect

![How the tables connect](/tables.svg)

- **`jobs.deployment_id` is unique**, so a deployment can't be queued twice. The database enforces this, even if the code has a bug.
- **`app_id` is stored on jobs too**, although the deployment already has it. Listing an app's jobs then needs no join.
- **`current_deployment` is emptied, not blocked**, if that deployment is deleted.

## Rules in the database

`CHECK` rules allow only known statuses, ports from 1 to 65535 and valid JSON in `env`. The code checks these too. The database is the last line of defence, for a mistake in the code or a change made by hand.

Deleting an app deletes its deployments and jobs.
