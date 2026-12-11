# oa2m-arch-cleanup-tests — close the S5 review's view-test gaps

Source: `reports/oa2m-arch-s5-review.md`, "Test coverage" section. Base: main `e513419` + this
brief. Lane: ui (tests). Worker: aider. Timeout: 15m.

Files: app/tests/architecture_view.rs

Tests only. Do not change any file under `app/src/`. Use only the existing test hooks and helpers
already in `app/tests/architecture_view.rs` (`open_map`, `settle`, `arch_doc`, `task`,
`view.fx_counts(cx)`, `view.fx_field(cx)`, `view.fx_frame_pending()`, `view.live_packets()`,
`state.test_status(..)`, `state.apply_document(..)` + `cx.emit(StateEvent::Changed)`).
Copy the pattern of `a_live_field_schedules_a_30fps_tick` for feeding a state document.

## 1. Rename a misnamed test

`an_idle_map_has_no_packets_and_requests_no_frames` checks packets only. Rename it to
`an_idle_map_has_no_packets`. Body unchanged.

## 2. Reduced motion schedules no fx tick

New test `reduced_motion_schedules_no_fx_tick`, a copy of `a_live_field_schedules_a_30fps_tick`
with one change: before the `test_status(ConnectionStatus::Live)` line, turn reduced motion on:

```rust
cx.update(|cx| cx.set_reduce_motion(true));
```

Then settle and assert `!view.fx_frame_pending()`.

## 3. A model text change flashes through the real rebuild path

New test `a_model_change_flashes_the_value`:

1. `let (handle, state, view) = open_map(cx);`
2. Assert the baseline has no flash: `view.update(cx, |view, cx| assert_eq!(view.fx_counts(cx).2, 0));`
3. Apply `arch_doc()` again with codex's model changed:
   ```rust
   state.update(cx, |state, cx| {
       let mut doc = arch_doc();
       doc["strategy"]["agents"][0]["model"] = serde_json::json!("gpt-7-test");
       let _ = state.apply_document(a2m_api::Route::State, doc);
       cx.emit(StateEvent::Changed);
   });
   settle(cx, handle);
   ```
4. Assert `view.fx_counts(cx).2 >= 1` with the message `"a changed model value flashes"`.

(`strategy.agents[0]` is codex in `arch_doc()`.)

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 436 tests pass (434 + 2 new; the rename adds none).
