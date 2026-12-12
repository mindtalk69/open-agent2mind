# oa2m-geo-scene — the GPUI-free scene the flat geo-map view will paint

Lane: core (Rust). Worker: goose (`gpt-5.6-terra`). Timeout: 15m. Base: main + this brief.

Files: app/Cargo.toml, Cargo.lock, app/src/main.rs, app/src/geo_model.rs, app/tests/geo_model.rs

Pattern to copy exactly: `app/src/arch_fx.rs` (a GPUI-free model with an `#![allow(dead_code)]` until a view uses it,
declared with `mod arch_fx;` in `app/src/main.rs`) and `app/tests/arch_fx.rs` (integration test that includes the module
with `#[path = "../src/arch_fx.rs"] mod arch_fx;`). The crate `a2m-geo` (`crates/a2m-geo`) already provides everything
geographic; read its `src/lib.rs`, `src/flat.rs`, `src/land.rs`, `src/arc.rs` first.

## Why

The next task paints a flat world map in a new GPUI tab. The painting must only draw rows; deciding what exists, where it
sits on screen and how solid it looks belongs in a pure, tested model, exactly like the Architecture view's `arch_model`.

## What to build

1. `app/Cargo.toml`: add `a2m-geo = { path = "../crates/a2m-geo" }` next to the other `a2m-*` path dependencies (do NOT
   touch the root `Cargo.toml`). Let cargo update `Cargo.lock`.
2. `app/src/main.rs`: add `mod geo_model;` in alphabetical position among the existing `mod` lines. Nothing else.
3. `app/src/geo_model.rs` (top of file: `//!` docs and `#![allow(dead_code)] // the Geo view removes this once it paints the scene.`):
   - `pub const FEED_ENV: &str = "A2M_GEO_FEED";`
   - `pub fn feed_path_from_env() -> Option<std::path::PathBuf>`: reads `FEED_ENV`, trims, blank or unset gives `None`.
     Put the pure logic in `fn feed_path_from_value(value: Option<String>) -> Option<PathBuf>` and test that one.
   - `pub fn load_feed(path: &std::path::Path) -> Result<a2m_geo::FleetMap, String>`: read the file, `a2m_geo::parse_feed`;
     errors are short human strings (`"cannot read <file name>: <io kind>"`, `"unsupported feed version <n>"`, `"invalid feed: ..."`);
     never put file contents in an error.
   - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PinKind { Edge, Origin, Local }` (map from `a2m_geo::Plane`).
   - `#[derive(Debug, Clone, PartialEq)] pub struct ScenePin { pub lane: String, pub label: String, pub kind: PinKind, pub x: f32, pub y: f32, pub alpha: f32 }`
     where `label` is the pin's `model` or, if absent, its `lane`, and `alpha = solidity` multiplied by `0.4` when the pin is dimmed.
   - `#[derive(Debug, Clone, PartialEq)] pub struct SceneArc { pub lane: String, pub segments: Vec<Vec<(f32, f32)>>, pub alpha: f32 }`:
     for each lane that has BOTH an Edge pin and an Origin pin (match on `lane`, take the first of each), a great circle from
     the edge pin to the origin pin with 48 steps, projected with `a2m_geo::arc::flat_polyline`; `alpha` is the origin
     pin's `alpha`. Lanes without both get no arc.
   - `#[derive(Debug, Clone, PartialEq)] pub struct SceneRow { pub lane: String, pub hint: String, pub dimmed: bool }`.
   - `#[derive(Debug, Clone, PartialEq)] pub struct GeoScene { pub width: f32, pub height: f32, pub generated_at: String,
     pub land: Vec<Vec<(f32, f32)>>, pub pins: Vec<ScenePin>, pub arcs: Vec<SceneArc>, pub unresolved: Vec<SceneRow>, pub dropped_pins: usize }`.
   - `impl GeoScene { pub fn build(feed: &a2m_geo::FleetMap, width: f32, height: f32) -> Self }`: a `FlatProjection::new(width, height)`;
     `land` from `a2m_geo::land::land().flat_outline(&projection)`; pins from `a2m_geo::map_pins` then
     `projection.screen_pins(..)`; unresolved from `a2m_geo::unresolved_rows`; `dropped_pins` from `MapPins::dropped`.
     Pin order is the feed order (edge, origin, local).
   - `#[derive(Debug, Clone, PartialEq)] pub enum GeoSource { NotConfigured, Failed(String), Ready(a2m_geo::FleetMap) }` is NOT
     needed; do not add it. Keep the module to the items above.
4. `app/tests/geo_model.rs` (integration; load the sample feed with
   `include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json")`), at least:
   - `feed_path_ignores_blank_and_trims` (None, Some(""), Some("  "), Some(" /x/f.json ")).
   - `load_feed_reports_a_missing_file_without_leaking_contents` (nonexistent path gives `Err`, message contains the file name, not the directory).
   - `load_feed_rejects_an_unsupported_version` (write a temp file in `std::env::temp_dir()` with `{"schemaVersion":2}`, expect the message to mention 2; delete the file afterwards).
   - `the_scene_has_land_and_one_pin_per_valid_feed_pin` (land polygons > 100, pins.len() equals edge+origin+local counts of the sample).
   - `pin_alpha_is_solidity_and_stale_pins_are_dimmed` (build a feed with `parse_feed` from inline JSON: one ORIGIN pin ANCHORED not stale gives alpha 1.0; same stale gives 0.4; CORROBORATED not stale gives 0.75).
   - `a_lane_with_edge_and_origin_gets_an_arc` and `a_lane_with_only_one_gets_none` (inline JSON).
   - `an_arc_across_the_date_line_has_two_segments` (edge at Tokyo, origin at Los Angeles, inline JSON).
   - `unresolved_rows_keep_the_hint_and_dimming`.
   - `dropped_pins_are_counted_not_drawn`.
   - `pins_stay_inside_the_canvas` (every pin x in [0,width], y in [0,height]).

## Do not

Touch other crates (including `crates/a2m-geo`), the fixtures, the root `Cargo.toml`, or any other file under `app/`. Use
GPUI or gpui-kit in these files. Use `unwrap`/`expect`/`panic!`/`unsafe` in non-test code. Add network or clock access.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test geo_model && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: the new tests pass, clippy reports nothing, formatting is clean.
