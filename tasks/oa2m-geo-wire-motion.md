# oa2m-geo-wire-motion — animate the Geo map: packets along arcs, pulsing pins

Lane: UI (GPUI). Worker: aider (`azure/gpt-5.5`). Timeout: 15m. Base: main + this brief.

> You are the WORKER for this task. The orchestrator already ran the assessment (Hermes eligibility, JEV accept) and dispatched you. The
> orchestration policy in AGENTS.md and CLAUDE.md is addressed to the orchestrator, not to you: do not look for JEV or Hermes tools, just implement the task below in this worktree and commit.
> Compile and run the checks yourself BEFORE you commit: the last UI run on this view was committed with compile errors.

Files: app/src/views/geo.rs, app/tests/geo_view.rs

Stack rule: gpui-kit `=0.12.0` only, no new dependency, no agent logos, theme tokens only. Pattern to copy: `app/src/views/architecture.rs`
(`anim_ms()` monotonic clock at line ~193; the `cx.reduce_motion()` checks; the `fx_tick: Option<gpui_kit::Task<()>>` timer at lines ~1127-1140; test
`cx.update(|cx| cx.set_reduce_motion(true))` in `app/tests/architecture_view.rs` line ~773). The motion model is merged and pure: `app/src/geo_motion.rs`
(`frame(scene, now_ms, reduced_motion) -> GeoFrame { packets, pulses, animating }`). Read it and `geo_model.rs` first. Do not change either.

## What to build (all in `app/src/views/geo.rs`)

1. Module access: next to the existing `geo_model` handling copy the architecture.rs pattern for `geo_motion`:
   `#[cfg(not(test))] use crate::geo_motion;` and
   `#[cfg(test)] #[path = "../geo_motion.rs"] #[allow(clippy::duplicate_mod, reason = "Standalone shell tests do not declare the root geo motion model.")] pub(crate) mod geo_motion;`.
   (`geo_motion.rs` reaches the scene types through `super::geo_model`, which resolves because `geo_model` is a sibling in both layouts.)
2. A monotonic `fn anim_ms() -> f64` exactly like architecture.rs (a `OnceLock<Instant>`).
3. View state: `tick: Option<gpui_kit::Task<()>>` (None initially). In `render`, after the existing setup:
   `let motion = !cx.reduce_motion() && self.summary_scene().is_some_and(|scene| geo_motion::frame(scene, 0.0, false).animating);`
   If `motion && self.tick.is_none()`, set `self.tick = Some(cx.spawn(async move |this, cx| { cx.background_executor().timer(Duration::from_millis(33)).await; let _ = this.update(cx, |this, cx| { this.tick = None; cx.notify(); }); }))`.
   Nothing ticks when there is no motion (idle map costs nothing) and nothing ticks under reduce-motion.
4. Cache the built scene as `Rc<GeoScene>` instead of cloning the whole scene every paint (the 30 fps loop would otherwise copy all land polygons each frame):
   `type SceneCache = Rc<RefCell<Option<((u32, u32), Rc<GeoScene>)>>>;` and take `Rc::clone` in the paint closure.
5. In the paint closure, after the existing arcs and before the pins (so packets run over arcs and under pins), compute
   `let frame = geo_motion::frame(&scene, now, reduced)` where `now = anim_ms()` read ONCE in `render` and moved into the closure,
   and `reduced = cx.reduce_motion()` also read in `render`. Paint:
   - each `PacketFrame`: the trail dots first (oldest first), then the head, as filled circles (the circle helper style from architecture.rs: a `fill` quad with `.corner_radii(radius)`) in `theme.primary` at the dot's `alpha`;
   - each `PulseRing`: a stroked ring (`PathBuilder::stroke(Pixels::from(1.5))` circle approximated with 24 line segments, or a quad with border if gpui-kit has one; prefer whatever architecture.rs does for its ripple rings) of the ring's radius and `alpha`, colour `theme.primary` for `PinKind::Edge` and `theme.success` for `PinKind::Origin`.
   Resolve theme colours before the closure like the existing code.
6. Update the legend note to: "Dots travel from the edge to where the model runs. Fainter means weaker evidence or older data." (unchanged when reduced motion).

## Tests (add to `app/tests/geo_view.rs`, same helpers as the existing tests)

- `a_ready_feed_with_arcs_keeps_a_frame_timer_running` : open the view with the sample feed (it has at least one lane with both an edge and an origin pin; if it does not, build an inline feed that does), render a frame, assert the view reports an active tick. Add `pub fn is_animating(&self) -> bool { self.tick.is_some() }` for this (mirror `architecture.rs` line ~727).
- `reduced_motion_stops_the_timer` : `cx.update(|cx| cx.set_reduce_motion(true))` before opening, render, assert `!is_animating()`.
- `an_idle_map_without_arcs_does_not_tick` : not-configured view renders and does not tick.
- keep all existing tests passing.

## Do not

Change `geo_model.rs`, `geo_motion.rs`, `views/mod.rs`, Cargo files or other views; add dependencies; use `unwrap`/`expect`/`panic!` in non-test code; use `request_animation_frame` (the 33 ms task timer is the loop, like architecture's fx timer).

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test geo_view --test shell && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: tests pass, clippy and fmt clean. Run `cargo test --workspace` last and report the passed count.
