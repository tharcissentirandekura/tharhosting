# Architecture

tharhosting is one process with two halves. The **API** accepts work and answers questions. The **worker** does the slow part, one deploy at a time. They meet in the database, where the `jobs` table is the queue.

![The parts of tharhosting](/architecture.svg)

## Modules

| Module | Responsibility |
|---|---|
| [`api`](/api/) | HTTP: routes, authentication, request and response shapes |
| [`services`](/services/) | What the API can do, plus the `Deployer` |
| [`worker`](/worker/) | Claims jobs, runs deploys and saves the results |
| [`db`](/db/) | Every SQL statement and the migrations |
| [`domain`](/domain/) | The rules: what an app is, and what's allowed |
| [`tools`](/tools/) | Running `git` and `docker`, and logging in to GitHub |
| [`storage`](/storage/) | Files on disk: checkouts and deploy logs |
| `config` | Reads the [environment variables](/env) once, at startup |
| `context` | Builds everything and connects it |

## What happens on a deploy

![A deploy from request to result](/deploy-sequence.svg)

1. `POST /api/apps/{app}/deploy` reaches the `DeploymentService`.
2. In one transaction it marks the app `deploying`, saves a `queued` deployment and queues a job.
3. The API answers `202 Accepted`. Nothing has been built yet.
4. The worker claims the job and takes the app's permit, so nothing else can change the app.
5. The `Deployer` clones, builds and replaces the container. See [Deploy Steps](/worker/deploy-steps).
6. The worker saves the result on the job, the deployment and the app, in one transaction.

## Why it's built this way

**A queue between accepting and doing.** Builds take seconds or minutes. The client doesn't wait, and a deploy survives a restart because it was saved first. Amazon Simple Queue Service (SQS) with a separate worker plays the same role on AWS.

**The deployment and its job are saved together.** Otherwise a crash between the two writes could leave a deployment that nothing will ever run. This is the transactional outbox pattern.

**One operation per app at a time.** Deploying, starting, stopping, updating and deleting all need the app's permit from the `AppOperationCoordinator`. The permits live in memory, so this works for a single server process, not for several.

**SQLite and not a database server.** One server process writes to the database, so there's nothing to share over a network. It keeps setup to one binary and makes a backup one file. The cost is that tharhosting can't run on two machines at once.

**A table and not a message broker for the queue.** The job and the deployment can then be saved in the same transaction, which isn't possible when the queue is a separate system. The cost is that the worker has to ask for work every second.

## What each guarantee rests on

| Guarantee | What provides it | Where it stops |
|---|---|---|
| An accepted deploy isn't lost | Deployment and job are saved together, before the `202` | A power cut can lose the last few commits |
| A job isn't run by two workers | Claiming is one SQL statement | Retries after a restart run it again on purpose |
| Two operations don't touch one app | Permits in memory | Only inside one process |
| Statuses agree with each other | The result is saved in one transaction | Docker isn't part of it: see below |

**Docker and the database can disagree.** No transaction covers both. If the server dies after starting a container but before saving the result, the new version runs while the job still says `running`. The retry on the next start fixes this by deploying again. If an app crashes later on its own, nothing updates its status.

## What would have to change to grow

| To get | You would need |
|---|---|
| Several deploys at once | More workers. Claiming already allows it |
| Several servers | Permits in the database, a shared database and a way to choose a server for each app |
| No downtime | A proxy in front of the apps, as in the [health check plan](/next-features/health-check#part-3-no-downtime) |
