# Best Practices

The rules the code follows. Keep to them when you add something.

## Keep each layer to its job

Handlers translate HTTP and call a service. Services decide what to do. Only `db` runs SQL, and only `tools` starts other programs. If a handler needs a query, add a method to a repository and call it through a service.

## Save together what must agree

If two rows only make sense together, write them in one transaction. A deploy's result touches the job, the deployment and the app, so all three are saved at once or not at all.

## Guard every status change

An update that moves something to a new status also checks the old one, and reports whether it changed anything:

```sql
UPDATE jobs SET status = 'running' WHERE id = ? AND status = 'claimed'
```

A repeated or late update then does nothing, instead of overwriting a result.

## Make work safe to repeat

A deploy can be interrupted and run again from the start. Each step has to work when an earlier attempt stopped halfway: the checkout is cleared first, the image tag comes from the deployment id, and the old container is removed before the new one starts.

## Give errors a type and a hint

`GitError` and `DockerError` have a variant for each problem worth telling apart, with a message and, where one helps, a hint. Add a variant only when the message or the handling differs. Everything else goes in `Other`, with the tool's own output.

## Keep secrets out of logs

Never write a token or an app's environment values to a log or an error. Mask them where the text is created, not where it's printed. Pass tokens to `git` through its environment, never as an argument.

## Pass dependencies in

Types receive what they need through `new`, and `AppContext` builds them all in one place. There are no `with_*` setters, so nothing can be used half-configured.

## Delete what nothing uses

Remove old names and re-exports in the same change that makes them unnecessary.

## Before you commit

```bash
make typecheck   # format, check, clippy and tests
```

Tests don't touch your Docker containers: the API tests replace `git` and `docker` with a command that always fails.
