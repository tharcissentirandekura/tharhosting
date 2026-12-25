# Failures and Restarts

![The life of a job](/job-states.svg)

There are two very different kinds of failure. A deploy that **fails** has given its answer: the code doesn't build. A deploy that's **interrupted** hasn't given one yet, so it's tried again.

## When a deploy fails

What happens to the app depends on whether the old container was touched.

| Failed while | Old container | App status |
|---|---|---|
| Fetching, checking or building | Untouched | Back to `running` or `stopped`, as it was |
| Replacing the container | Already removed | `failed` |

If the app wasn't running or stopped before, it becomes `failed`.

If another deploy of the app is waiting, the app stays `deploying`. The waiting deploy is told what to go back to if it fails early too.

A failed deploy isn't retried. The same code would most likely fail the same way, so fix the cause and deploy again.

## When two deploys are waiting

![Two deploys of the same app](/queued-deploys.svg)

Deploy 2 is queued while the app is `deploying`, so that's what it saves as the status to go back to. It would be wrong by the time it's needed. So when deploy 1 finishes, it updates the deploys that are still waiting, in the same transaction as its own result.

## When the server restarts

Stopping the server interrupts a running deploy. On the next start, before the worker begins:

1. Interrupted jobs go back in the queue, in their original place.
2. Their deployments go back to `queued`.
3. A job that has already been tried three times fails instead, along with its deployment. The app is marked `failed` too, unless another deploy of it is waiting.

The third rule stops a deploy that crashes the server from doing it forever. Amazon Simple Queue Service (SQS) does the same with a maximum receive count and a dead-letter queue.

An interrupted deploy starts again from the first step, and both attempts are in its log.

::: tip
Stopping the server yourself uses up an attempt too. Interrupt the same deploy three times and it's marked `failed`.
:::

## When the result can't be saved

If the database fails at the very end, nothing is saved. The job stays `running` until the next restart, and is then retried like any interrupted job.

## Why running a deploy twice is safe

A job can run more than once: the server may stop after the work is done but before the result is saved. This is called **at-least-once delivery**, and it only works if a repeat does no harm:

| Step | On a repeat |
|---|---|
| Checkout | Deleted and cloned again |
| Image | Same tag, because it comes from the deployment id |
| Container | The old one is removed by name first, even if the interrupted attempt started it |
| Log | The second attempt is added below the first |

One thing can differ: the branch may have moved, so the second attempt can build a newer commit. The deployment records the commit that was actually used.
