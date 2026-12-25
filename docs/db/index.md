# Overview

tharhosting stores everything in one SQLite file, `tharhosting.db`. All SQL lives in `src/db/repo/`, with one repository per table.

| Repository | Table |
|---|---|
| `AppRepo` | `apps` |
| `DeploymentRepo` | `deployments`, and the changes that go with them in `apps` and `jobs` |
| `JobRepository` | `jobs` |

Get one from `Database`: `db.apps()`, `db.deployments()` or `db.jobs()`. The connection pool never leaves the `db` module, so no other code can run SQL.

## Changing several tables at once

![Why the deployment and its job are saved together](/transaction.svg)

Start a transaction, run each statement on it, then commit:

```rust
let mut tx = self.pool.begin().await?;
sqlx::query(DEP).bind(id).execute(&mut *tx).await?;
sqlx::query(APP).bind(app_id).execute(&mut *tx).await?;
tx.commit().await?;
```

If anything fails before `commit`, dropping `tx` undoes it all. Use `&mut *tx` for every statement: one that uses `self.pool` runs outside the transaction.

When the SQL belongs to another repository, give that repository a method that takes the connection. `JobRepository::enqueue_in` is an example.

### Start with a write

Begin a transaction with an `UPDATE` or `INSERT`, not a `SELECT`. SQLite lets only one connection write at a time. A transaction that reads first and writes later can be refused if someone else wrote in between, and waiting doesn't help. `DeploymentRepo::begin` updates the app first for this reason.

### Keep it short

Everyone else who wants to write is waiting. Never build an image or call GitHub inside a transaction. The worker does the slow work first, then saves the result in a few milliseconds.

## SQLite settings

| Setting | Why |
|---|---|
| WAL mode | Reads and writes don't block each other |
| `synchronous = NORMAL` | Faster. A power cut can lose the last few commits, but not damage the file |
| Foreign keys on | Deleting an app deletes its deployments and jobs |
| 5 second busy timeout | A write waits for another to finish instead of failing |
