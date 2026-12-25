# Migrations

The schema is built by the SQL files in `src/db/migrations/`. They are compiled into the program and applied at startup, so a server only needs the binary.

![What happens to each migration at startup](/migrations.svg)

## Add a migration

Create a file with a later timestamp than the others:

```
src/db/migrations/20270115120000_add_health_check_to_apps.sql
```

Then run the server or the tests, and it's applied.

::: danger Never edit a migration that has been applied
sqlx remembers a checksum of each one. If the file changes, the server refuses to start with that database. Write a new migration instead.
:::

SQLite can't change a `CHECK` rule on an existing table. To change one, create a new table, copy the rows, then swap the names.

## Tests

Database tests get their own empty database with every migration applied:

```rust
#[sqlx::test(migrations = "src/db/migrations")]
async fn claiming_an_empty_queue_returns_none(pool: SqlitePool) { … }
```
