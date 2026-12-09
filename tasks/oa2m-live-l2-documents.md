# Task: oa2m-live L2 - plans, assessments, coordination and notices from the server

Plan: docs/spec/live-connection-plan.md (r1, approved). Contract: docs/spec/app-state-interface.md.
Use the installed `gpui-kit` skill. Check APIs against the sources in the Cargo registry; do not guess.

Files: app/src/state.rs, app/tests/live_connection.rs
Capabilities: Rust, async, gpui-kit. Impact: moderate.

## Goal
A connected app fills `plans()`, `plan(id)`, `assessments()`, `coordination()` and `notices()` from the server and
keeps them fresh. Read-only. No new public API, no new dependency, no change to crates or views.

## Behaviour
- After the Version check succeeds, fetch these on the existing network thread, concurrently with the live feed (a slow
  or failing route must never delay live messages): at once, then every 15 s.
  - `Route::Plans` -> `PlansResponse`: rows via `a2m_model::plan_rows`, details = `plans`.
  - `Route::Assessments` -> `AssessmentsResponse`: via `a2m_model::assessment_rows`.
  - `Route::Coordination` -> `serde_json::Value`: array `recent`; `CoordinationEntry { id, at, summary }` where
    summary is `detail`, or `type` when detail is missing/empty. Skip items without a string `id` or `at`.
  - `Route::Notices` -> `NoticesResponse`: skip `dismissed`; severity "high" => Danger, "medium" => Warning, else Info;
    `title` = title, else kind, else id; `body` = the non-empty of kind, project, agent joined with " · "; `action` = None.
    Keep the server's order.
- Each route is independent: on any error or `ok:false`, keep that route's last good data and leave `status()` alone
  (status describes the live feed only).
- `cx.notify()` + `StateEvent::Changed` only when stored data actually changed.
- `connect` again or dropping the entity stops the old fetching; old data never reappears.
- Never log, print or render the token or the config.

## Tests (app/tests/live_connection.rs, fake server only, never port 7417)
- All four appear with the mapping above (include a dismissed notice, an item with empty detail, and a high severity).
- A route returning 500 leaves the others filled and status Live; an unchanged refetch does not notify.
  If a test needs a shorter refresh interval, say so in your report instead of adding public API; testing the second
  fetch with a real wait of the 15 s interval is acceptable in one test.
- The fake server may answer these routes by path so existing tests keep their reply order. Do not delete, skip or
  weaken any existing assertion.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
