# oa2m-arch-s5-fix — fix the S5 review's blocking findings

Source: `reports/oa2m-arch-s5-review.md` (codebuddy, verdict reject). Base: main `7c84d7d` or later.
Lane: ui. Worker: aider. Timeout: 15m.

Files: app/src/views/architecture.rs, app/tests/architecture_view.rs

## 1. Packets only for the shown project (review blocking 1)

In `ArchitectureView::observe_tasks` (`app/src/views/architecture.rs`, the `for task in &tasks`
loop), skip effects for a task whose project is not the shown one, but still remember it:

```rust
let in_scope = self.project_name.is_none()
    || task.project.as_deref() == self.project_name.as_deref();
```

Only when `in_scope` run the `effects_for` loop. `self.seen.insert(task.id.clone(), task.clone())`
stays unconditional (an out-of-scope task must not become news after a project switch). This is
the same filter `arch_model::exec_counts` uses.

## 2. No fx frames under reduced motion (review blocking 2, orchestrator-narrowed)

In `render`, change
`if self.fx.is_animating(now) || (!fx.frozen && !cx.reduce_motion())`
to
`if !cx.reduce_motion() && (self.fx.is_animating(now) || !fx.frozen)`.

Do NOT stop frames when the field is frozen while a ripple is live: the JS loop keeps drawing on a
frozen field, so ripples and packets finish on an offline source. Only reduced motion stops all
frames. The packet gate above it already checks `!cx.reduce_motion()`; leave it.

## 3. No packet paint in the Sender phase (review non-blocking 1)

Where `PacketPaint` values are built from `frames`, keep only frames with
`frame.phase == arch_motion::PacketPhase::Travel` (the label code already does this).

## Tests to add in `app/tests/architecture_view.rs`

Copy the style of `a_task_starting_sends_a_packet_on_its_dispatch_route` and the S4b-2 tests.

- `another_projects_task_sends_no_packet`: `open_map` (shows `agent2mind`). Build a codex task with
  the `task(...)` helper, set `task.project = Some("sapa-bnn".into())` on both the Queued and the
  Running copy; `observe_runs(vec![queued])` then `observe_runs(vec![running])`;
  assert `live_packets() == 0`.
- `a_live_source_with_one_running_agent_gives_the_field_energy`:
  `state.update(cx, |state, _| state.test_status(ConnectionStatus::Live))`; apply a copy of
  `arch_doc()` whose `"capabilities"` is
  `{"agents": [{"id": "codex", "capacity": {"activeRuns": 1}}]}` with
  `state.apply_document(a2m_api::Route::State, doc)` + `cx.emit(StateEvent::Changed)` (as
  `apply_arch_fixture` does), `settle(cx, handle)`; then `fx_field(cx)` has `energy == 0.35`
  (`0.22 + 1 × 0.13`) and `frozen == false`.

If the second test's card does not come out Running, say so in your report and leave the test
out rather than weakening it.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
