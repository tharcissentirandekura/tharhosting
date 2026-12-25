# Jobs

A job is the server's side of a deployment: its place in the queue, and how many tries it has taken. Each deployment has one job.

Use a deployment to answer "is my version live?", and a job to answer "is it waiting, and has it been retried?"

Jobs are read-only. Deploying an app creates one.

![How jobs move through the queue](/job-queue.svg)

## Job or deployment?

They describe the same deploy, for different readers:

| | Deployment | Job |
|---|---|---|
| Answers | Is my version live? What was built? | Is it waiting? Has it been retried? |
| Has | Commit, image, log | Place in the queue, attempts, previous status |
| Useful to | Whoever deploys the app | Whoever runs the server |

![One deploy, seen in three places](/job-timeline.svg)

Keeping them apart means the queue can change, for example with more workers, without changing what a deployment looks like to clients.

## List jobs

`GET /api/jobs` lists jobs from every app. `GET /api/apps/{app}/jobs` lists one app's jobs. Both return the 100 most recent, newest first.

Add `?status=` to filter:

```bash
curl "localhost:8900/api/jobs?status=queued"
```

## Read a job

`GET /api/jobs/{id}`

```json
{
  "id": "a529c150-ae6e-4f2a-b37b-60d2a0427348",
  "app_id": "3f0c8a52-6a0e-4a53-9d0b-5f3d5f0f6f11",
  "deployment_id": "0b8f2a9e-8f55-4c0e-9a43-6f7f0b6c1d22",
  "previous_status": "running",
  "status": "finished",
  "attempts": 1,
  "error": null,
  "created_at": "2026-12-24T18:00:00Z",
  "claimed_at": "2026-12-24T18:00:01Z",
  "finished_at": "2026-12-24T18:00:21Z"
}
```

![The life of a job](/job-states.svg)

| Status | Meaning |
|---|---|
| `queued` | Waiting for the worker |
| `claimed` | The worker has it, and may be waiting for the app to be free |
| `running` | The deploy is running |
| `finished` | The deploy succeeded |
| `failed` | The deploy failed. `error` says why |

`stale` is also accepted as a filter, but nothing sets it any more.

`previous_status` is the app's status before the deploy. It's used to restore the app if the deploy [fails early](/worker/failures-and-restarts).

## Reading the queue

| You see | It means |
|---|---|
| Many `queued`, one `running` | Normal when several apps deploy at once. There's one worker |
| One `claimed` for a long time | The worker is waiting for that app, which is busy with another operation |
| `attempts` above 1 | The server stopped during an earlier attempt |
| `failed` after 3 attempts | The server stopped every time. Check whether this deploy crashes it, for example by using all the memory |
| `running`, but the deploy log has ended | The result couldn't be saved. It's retried when the server restarts |

To see how long a job waited, compare `created_at` with `claimed_at`. If that keeps growing, one worker isn't enough. On AWS, the age of the oldest message in Simple Queue Service (SQS) is the usual signal for adding workers.
