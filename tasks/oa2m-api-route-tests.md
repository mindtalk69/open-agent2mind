# oa2m-api-route-tests — pin every Route's path and query

Lane: tests. Worker: kilocode (first real task on `azfoundry/gpt-6-astra`; lane verification evidence).
Timeout: 15m. Base: main + this brief.

Files: crates/a2m-api/tests/routes.rs

Tests only. Create the one new file above. Do not change any other file, especially nothing under
`crates/*/src/`.

## Why

`Route::path_and_query()` in `crates/a2m-api/src/routes.rs` builds every URL the client sends, and it
is the read-only boundary (R8). Today only `Plan` and one live route are checked
(`crates/a2m-api/tests/live.rs`). A typo in any other path would ship unnoticed.

## What to write

New integration test file `crates/a2m-api/tests/routes.rs`, starting with `use a2m_api::*;` (copy the
style of `crates/a2m-api/tests/live.rs`). For each case assert the exact tuple returned by
`path_and_query()`: the path `String` and the `Vec<(&'static str, String)>` query, in order.

Read the expected values from `crates/a2m-api/src/routes.rs`; do not invent paths. One `#[test]` per
group below:

1. `fixed_routes_have_no_query`: `State`, `Plans`, `Assessments`, `Coordination`, `Notices`,
   `Version`, `ProjectsAudit`, `OrchestratorProfiles`, `Roles` each map to their path with an empty query.
2. `id_routes_put_the_id_in_the_path`: `Plan { id: "p-1" }` → `/api/plans/p-1`;
   `ProjectFleet { name: "oa2m" }` → `/api/projects/oa2m/fleet`; both with an empty query.
3. `live_stream_query`: `LiveStream` with `LiveSource::Dispatch` and `run: None` → only `("source","dispatch")`;
   with `LiveSource::Orca` and `run: Some("r1")` → `("source","orca"), ("run","r1")`.
4. `live_state_query_order`: `LiveState` with every option set (`run: Some("r1")`, `since: Some(42)`,
   `boot: Some("b")`) → `source, run, since, boot` in that order; with all `None` → only `source`.
5. `coordination_inbox_limit`: `limit: None` → empty query; `limit: Some(5)` → `("limit","5")`.
6. `runs_log_query`: `RunsLog { project: "p", worktree: "w", offset: 7 }` →
   `/api/runs/log` with `project, worktree, offset` in that order, offset `"7"`.
7. `orca_output_cursor`: `cursor: None` → only `dispatch`; `cursor: Some("c")` → `dispatch, cursor`.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 443 tests pass (436 + 7 new), clippy and fmt clean.
