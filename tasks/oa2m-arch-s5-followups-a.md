# oa2m-arch-s5-followups-a — monotonic fx clock, 30 fps field cap, roster in the fx scope

Source: `reports/oa2m-arch-s5-review.md`, non-blocking findings 2, 4 and 5. Base: main `cc2e248` or later.
Lane: ui. Worker: aider. Timeout: 15m. Task B (route caching, finding 3) follows this one; do not
touch route or packet paint code here.

Files: app/src/views/architecture.rs, app/tests/architecture_view.rs

## 1. Monotonic animation clock (finding 5)

JS animates on `performance.now()`. Add next to `now_ms()` in `app/src/views/architecture.rs`:

```rust
/// Animation clock in ms: monotonic, like `performance.now()`. A system clock
/// change must not stretch or cut short packets, ripples or flashes.
fn anim_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}
```

(`use std::sync::OnceLock; use std::time::Instant;`.) Replace EVERY `now_ms() as f64` in this file
with `anim_ms()` (motion, acks, fx commit, fx frame, the `fx_commit_states` / `fx_counts` /
`fx_field` test hooks, render). Keep `now_ms()` (wall clock, i64) ONLY for `ArchInput.now_ms` in
`derive_map`: task ages and freshness are wall-clock facts.

## 2. Cap the ambient field at 30 fps (finding 2)

JS draws the fx canvas only when `elapsed >= FRAME_MS` (`arch_fx::FRAME_MS`, 1000/30). Packets keep
the display rate. In `render`, the fx block today is:

```rust
if !cx.reduce_motion() && (self.fx.is_animating(now) || !fx.frozen) {
    window.request_animation_frame();
}
```

Replace it with a single pending timer instead of a display-rate frame. Add a field
`fx_tick: Option<Task<()>>` to `ArchitectureView` (initialised `None` in `new`; `Task` is GPUI's
`gpui_kit::Task`, NOT `a2m_api::Task` which this file already imports — write `gpui_kit::Task<()>`).
Then:

```rust
if !cx.reduce_motion() && (self.fx.is_animating(now) || !fx.frozen) && self.fx_tick.is_none() {
    self.fx_tick = Some(cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_secs_f64(arch_fx::FRAME_MS / 1000.0))
            .await;
        let _ = this.update(cx, |this, cx| {
            this.fx_tick = None;
            cx.notify();
        });
    }));
}
```

The same `cx.spawn(async move |this, cx| { cx.background_executor().timer(..).await; this.update(..) })`
pattern is in `app/src/views/mod.rs` (`status_clock`). The packet `request_animation_frame` block
above it stays as it is. Reduced motion still stops everything.

Add a test hook beside `fx_field`, same attributes (`#[cfg(test)]` + `#[allow(dead_code, ...)]`):

```rust
pub(crate) fn fx_frame_pending(&self) -> bool { self.fx_tick.is_some() }
```

## 3. Agent roster in the fx scope (finding 4)

JS `scopeKey` is `exec + '|' + agent ids`: a lane added or removed is a new picture, not news. In
`fx_snapshot`, build the scope from the project and the card ids in `self.layout.cards` order:

```rust
let roster: Vec<&str> = self.layout.cards.iter().map(|(id, _)| id.as_str()).collect();
scope: format!("{}|{}", self.project_name.as_deref().unwrap_or(""), roster.join(",")),
```

(Adjust the iteration to `self.layout.cards`' real type; it is already iterated as `(id, rect)` in
`fx_snapshot`.) `fx_scope` (the project-only clear in `rebuild`) stays as it is.

Add a test hook: `pub(crate) fn fx_scope_key(&self) -> String { self.fx_snapshot().scope }`, same
attributes as the other hooks.

## Tests to add in `app/tests/architecture_view.rs`

Copy the style of `an_offline_source_freezes_the_field` and
`a_live_source_with_one_running_agent_gives_the_field_energy`.

1. `a_live_field_schedules_a_30fps_tick`: set `test_status(ConnectionStatus::Live)` and the same
   `capabilities.agents` doc as the live-energy test, emit `StateEvent::Changed`, `settle`, then
   assert `view.fx_frame_pending()` is true.
2. `an_offline_idle_field_schedules_no_tick`: `open_map` (sample is Offline, no effects), `settle`,
   assert `view.fx_frame_pending()` is false.
3. `the_fx_scope_names_the_project_and_its_agents`: `open_map`; assert
   `view.fx_scope_key()` starts with `"agent2mind|"` and contains `"codex"`.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

All 429 existing tests plus the 3 new ones pass. No `px()` in views (design token test).
