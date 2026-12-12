# oa2m-geo-motion — GPUI-free motion model for the geo map (packets along arcs, pin pulses)

Lane: core (Rust). Worker: goose (`gpt-5.6-terra`). Timeout: 15m. Base: main + this brief.

Files: app/src/geo_motion.rs, app/src/main.rs, app/tests/geo_motion.rs

Pattern to copy exactly: `app/src/arch_motion.rs` (pure, no GPUI, no clock: every time-dependent call takes `now_ms: f64`) and its
integration test `app/tests/arch_motion.rs`; module declaration as in `app/src/main.rs` (`mod arch_motion;`) and
`#![allow(dead_code)] // the Geo view removes this once it paints the frame.` at the top of the new module. Input comes from
`app/src/geo_model.rs` (`GeoScene`, `SceneArc`, `ScenePin`, `PinKind`); read it first. Do not change it.

> You are the WORKER for this task. The orchestrator already ran the assessment (Hermes eligibility, JEV accept) and dispatched you. The
> orchestration policy in AGENTS.md and CLAUDE.md is addressed to the orchestrator, not to you: do not look for JEV or Hermes tools, just implement the task below in this worktree and commit.

## What to build

`app/src/geo_motion.rs` (a `//!` doc, then):

- Constants: `pub const PACKET_MIN_MS: f64 = 2400.0; pub const PACKET_MAX_MS: f64 = 5200.0; pub const PULSE_MS: f64 = 2600.0;`
  `pub const TRAIL: usize = 4; pub const TRAIL_STEP: f32 = 0.025;`
- `#[derive(Debug, Clone, Copy, PartialEq)] pub struct PacketDot { pub x: f32, pub y: f32, pub alpha: f32, pub radius: f32 }`
- `#[derive(Debug, Clone, PartialEq)] pub struct PacketFrame { pub lane: String, pub head: PacketDot, pub trail: Vec<PacketDot> }`
- `#[derive(Debug, Clone, PartialEq)] pub struct PulseRing { pub x: f32, pub y: f32, pub radius: f32, pub alpha: f32, pub kind: PinKind }`
- `#[derive(Debug, Clone, PartialEq, Default)] pub struct GeoFrame { pub packets: Vec<PacketFrame>, pub pulses: Vec<PulseRing>, pub animating: bool }`
- `pub fn arc_length(segments: &[Vec<(f32, f32)>]) -> f32`: summed polyline length of the segments (a date-line split adds no bridge).
- `pub fn point_along(segments: &[Vec<(f32, f32)>], t: f32) -> Option<(f32, f32)>`: position at fraction `t` (clamped 0..=1) of the total
  length, walking the segments in order; `None` for empty input; a zero-length path returns its first point.
- `pub fn packet_duration_ms(length_px: f32) -> f64`: linear from `PACKET_MIN_MS` at 0px to `PACKET_MAX_MS` at 1200px and above (clamped).
- `pub fn frame(scene: &GeoScene, now_ms: f64, reduced_motion: bool) -> GeoFrame`:
  - `reduced_motion` returns `GeoFrame::default()` (no packets, no pulses, `animating == false`).
  - Otherwise: one packet per arc. Its phase is `((now_ms + stagger) / duration) % 1.0` where `stagger` is
    `arc_index as f64 * 700.0` and `duration` is `packet_duration_ms(arc_length(..))`. Head alpha is `arc.alpha`
    multiplied by an envelope that fades in over the first 8% and out over the last 12% of the travel; head radius 3.0.
    `trail` has `TRAIL` dots at `phase - (i+1) * TRAIL_STEP` (skip dots whose phase is below 0), alpha `head_alpha * (1 - (i+1)/(TRAIL+1))`, radius shrinking from 2.6 by 0.4 each.
  - One pulse ring per Edge and Origin pin (never Local; local pins are still, they are yours): phase `((now_ms + pin_index*450) / PULSE_MS) % 1.0`;
    radius `6 + 14 * phase`; alpha `pin.alpha * 0.5 * (1 - phase)`; `kind` copied.
  - `animating` is true iff there is at least one packet or pulse.
  - A scene with no arcs and no Edge/Origin pins gives `GeoFrame::default()`.
- `app/src/main.rs`: add `mod geo_motion;` in alphabetical position. Nothing else.

`app/tests/geo_motion.rs` (copy the include structure of `app/tests/geo_model.rs`: `#[path]` includes of `geo_model.rs` and `geo_motion.rs`;
note `geo_motion.rs` uses `crate::geo_model` so declare it as `use super::geo_model::...` inside a `#[cfg(test)]`-free way: in the test crate root both modules are siblings,
so write `use crate::geo_model::...` in `geo_motion.rs` exactly as `arch_motion.rs` writes `use super::arch_model::RouteSeg;` and make the test include `geo_model` first. Follow whichever of the two the existing arch files use.)
Build scenes with `GeoScene::build(&parse_feed(include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json")), 1000.0, 500.0)` and inline JSON feeds. Tests, at least:
- `arc_length_sums_segments_and_ignores_the_split_gap`, `point_along_hits_the_ends_and_the_middle`, `point_along_handles_empty_and_zero_length`.
- `packet_duration_is_clamped_and_linear`.
- `reduced_motion_returns_an_empty_frame`.
- `one_packet_per_arc_and_it_moves_with_time` (same arc, two `now_ms` values, different head position).
- `the_packet_is_faint_at_the_ends_and_full_in_the_middle`.
- `trail_dots_follow_behind_and_are_dropped_below_zero_phase`.
- `local_pins_never_pulse_but_edge_and_origin_do`.
- `a_scene_without_arcs_or_pins_is_not_animating`.
- `frames_are_deterministic` (same inputs give equal frames).

## Do not

Use GPUI, a clock, randomness, `unwrap`/`expect`/`panic!`/`unsafe` in non-test code, or change any file outside the list.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test geo_motion && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: new tests pass, clippy and fmt clean.
