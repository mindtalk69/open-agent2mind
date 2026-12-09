# Task: oa2m-live L5 - run log (`/api/runs/log`) for the selected run

Plan: oa2m-live r1, L5. Read-only (PRD R10, ui-design.md "Runs (T4)"). Route already exists: `Route::RunsLog { project, worktree, offset }` (crates/a2m-api, do not edit crates/**).
Pattern to copy: `document_feed` / `FeedUpdate` / `apply_document` in app/src/state.rs. Keep parsing in small pure functions over `serde_json::Value`.

Files: app/src/state.rs, app/src/views/live.rs, app/tests/state.rs, app/tests/live_connection.rs, app/tests/runs.rs (new, only if no existing runs test file fits; check app/tests first)
Capabilities: Rust, tests. Impact: moderate. Do not change sample JSON, other views, model.rs, or any crate.

## Server contract (verified in agent2mind src/runs.mjs `readRunLog`)
`GET /api/runs/log?project=<p>&worktree=<slug>&offset=<n>` -> `{ok:true, offset, size, text, reset}`.
- `offset` = the next byte offset to ask for (`from + len`); `size` = file size; `text` = at most 64 KiB, secrets already redacted; `reset:true` means the log was truncated/replaced and `text` starts at byte 0.
- Errors: HTTP 404 `{error:"unknown project"}`, HTTP 400 `{ok:false,error}` (invalid/unknown worktree). A worktree without `.agent.log` returns `{ok:true,offset:0,size:0,text:"",reset:false}`.
- `project` and `worktree` come from the selected live `Task`: `task.project` and `task.worktree` (both `Option<String>`). If either is `None`, there is no log for that run.

## What to build
1. **Selection API (live mode only).** `AppState::select_run(&mut self, id: Option<&str>, cx: &mut Context<Self>)`. It stores the selected run id, clears the retained log, derives the target `(project, worktree)` from `self.live.task(id)`, and publishes it to the network thread through a `tokio::sync::watch` channel held in AppState (`Option<watch::Sender<Option<RunLogTarget>>>`, created in `connect`; reset with the rest of the state). Selecting the same run again is a no-op. In sample/offline mode (no feed) `log(id)` keeps returning `sample_log` exactly as today; do not break the existing sample tests.
2. **Log feed.** New `run_log_feed(client, watch::Receiver<..>, updates)` joined into `network_feed` next to the document feeds. While a target is set: request `Route::RunsLog` with the current offset; after a response with `offset < size` request again immediately (catch-up), otherwise wait 1.5 s (`tokio::select!` on the watch changing or the sleep; `MissedTickBehavior::Skip` style, no busy loop). On any request error or `ok:false`, keep the offset, back off (wait the normal interval), and never clear the lines. Per-request timeout is the client's; the loop must not hold the GPUI thread.
3. **Chunk apply.** New `FeedUpdate::RunLog { target: RunLogTarget, from: u64, response: Value }`. State accepts a chunk only if `target` equals the current selection AND `from` equals the retained offset (otherwise discard it: stale). On `reset:true` clear lines first. Append `text`: normalise `\r\n`, split on `\n`, carry an unterminated trailing fragment in a `partial` buffer and prepend it to the next chunk (so a line split across chunks is joined). Keep at most 5000 lines (drop oldest). Offset = `response.offset`. Emit `StateEvent::Changed` only when lines actually changed.
4. **Accessor.** `log(&self, run_id) -> &[String]`: live mode returns the retained lines only when `run_id` is the selected run, else `&[]`; sample mode unchanged.
5. **View hook.** app/src/views/live.rs: when the table selection changes (`TableEvent::SelectRow` path and wherever `selected_id` is set in `refresh`), call `state.update(cx, |s, cx| s.select_run(id, cx))`. Minimal edit, no layout/visual changes. Avoid `StateEvent::Changed` feedback loops (select_run must not emit when nothing changed).

A field the server does not send stays empty. Never log the token or put it in errors.

## Tests (no test deleted or weakened; fake local server only)
- Pure: chunk splitting (partial line carried across two chunks, `\r\n`, empty text, no trailing newline), reset clears, 5000-line cap drops oldest, stale chunk (wrong run or wrong `from`) ignored.
- Offset math: second request uses the `offset` returned by the first (fake server asserts query `offset`).
- live_connection: selecting a run with `project`+`worktree` requests `/api/runs/log` with those params and fills `log(id)`; a run with no worktree makes no request; 400/404 leaves previous lines intact; switching selection clears lines and restarts at offset 0.
- Re-select same run -> no extra `Changed`.

## Acceptance criteria
- [ ] Selecting a live run shows its log, following new bytes within about 1.5 s; switching runs shows the new run's log from the start
- [ ] No request is made when nothing is selected or the run lacks project/worktree
- [ ] Sample-mode behaviour and all existing tests unchanged
- [ ] cargo test, clippy, fmt green

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
