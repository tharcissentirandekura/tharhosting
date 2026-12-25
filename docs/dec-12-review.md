# Dec 12 Architecture Review — Implementation Plan

Source: CodeRabbit CLI review (`--base-commit 646a383`) covering the layered-architecture
refactor (`643d78b`, `b0f66cc`). 2 confirmed findings, no blocking architecture issues.

**Status: both fixed.** `jobs.rs` compiles, has tests, and backs the
[job queue](./next-features/job-queue). Log reads now seek to the offset, in
`DeployLogStore::read_from` (`src/storage/logs.rs`). The plan below is kept as
it was written.

## 1. `src/db/repo/jobs.rs` — fix WIP file so it compiles

Currently marked `// TODO: in progress` and does not compile.

- [ ] Add `use uuid::Uuid;`
- [ ] Fix `sqx::Error` typo → `sqlx::Error`
- [ ] Define the `SQL` identifier (currently `query_command` is built but `SQL` is
      referenced instead) — bind `query_command` into the `sqlx::query(...)` call
- [ ] Make `enqueue` an `async fn` (it calls `.await` but isn't declared async)
- [ ] Fix double-reference bug: `.execute(self.pool)` not `.execute(&self.pool)`
      — `pool` is already `&'a SqlitePool`, which implements `Executor` by value
- [ ] Compile and add a basic test (enqueue + read back a row) once the job
      queue processor design is ready to continue

## 2. `src/services/deployments.rs::read_logs` — avoid re-reading whole file

Currently (`line ~156-176`) reads the entire log file from disk on every poll
call via `tokio::fs::read`, then slices from `offset`. For a long-running
deployment being polled repeatedly, this is O(n²) I/O/memory over the deploy's
lifetime.

- [ ] Open the log file with `tokio::fs::File::open`
- [ ] On `NotFound`, preserve existing behavior (return empty `DeploymentLogs`
      with `next_offset: 0`, `done` computed from deployment status)
- [ ] Get file length (`metadata().len()`), clamp `offset` to it (same as
      current `offset.min(next_offset)` logic)
- [ ] `seek(SeekFrom::Start(start))` then read only the remaining bytes
      (`read_to_end` from that position) instead of reading from byte 0
- [ ] Keep the returned shape identical: `bytes`, `next_offset` (new file
      length), `done` (unchanged status check)
- [ ] Verify behavior is unchanged for: file missing, offset == 0 (first
      poll), offset == current length (no new data), offset > length
      (shouldn't normally happen, but clamp still applies)

## Notes

- No changes needed to the `api/routes` → `services` → `db/repo` → `domain`
  layering itself; it held up well under review.
- Neither fix is urgent/blocking — `jobs.rs` is unused WIP, and the log
  re-read only matters at scale (long deployments with large logs).
