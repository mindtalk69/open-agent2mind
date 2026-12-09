# Task: oa2m-live L5 fix - retarget the run log when the selected run gains project/worktree

Base: branch agent/codex/oa2m-live-l5-run-log (84edd6f). Same Files allowlist as the L5 brief (app/src/state.rs, app/src/views/live.rs, app/tests/state.rs, app/tests/live_connection.rs).

## Problem
`AppState::select_run` derives the `RunLogTarget` once and returns early when the id is unchanged. A queued/assigned run has no `project`/`worktree` yet, so its target is `None`; when the live snapshot later fills them in, the target is never recomputed and the log stays empty forever (the common "select a queued run, it starts" case).

## Change
- Recompute the target for the selected run whenever live data changes (call it from `refresh_live_views()` or the Message apply path), not only on selection change. If the selected run's derived target differs from the current `run_log.target` (None -> Some, or project/worktree changed), install it: bump the generation, reset the retained log, publish to the watch channel. If the derived target is unchanged, do nothing (no emit, no reset, no extra request).
- Keep `select_run`'s same-id no-op behaviour for the view hook.

## Tests
- Select a run with no worktree: no `/api/runs/log` request. Apply a snapshot patch giving it project+worktree: the log request starts at offset 0 and `log(id)` fills.
- Unchanged live updates after the target exists do not reset lines or send extra requests.
- All existing tests unchanged.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
