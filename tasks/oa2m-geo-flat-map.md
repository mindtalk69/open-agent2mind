# oa2m-geo-flat-map — pure geometry for the flat world map (projection, land outlines, great-circle arcs)

Lane: core (Rust). Worker: goose (`gpt-5.6-terra`). Timeout: 15m. Base: main + this brief.

Files: crates/a2m-geo/src/lib.rs, crates/a2m-geo/src/flat.rs, crates/a2m-geo/src/land.rs, crates/a2m-geo/src/arc.rs, crates/a2m-geo/tests/flat.rs

The data file `crates/a2m-geo/data/land-110m.json` already exists (Natural Earth 110m land, public domain; shape
`{"source": "...", "polygons": [[[lon, lat], ...], ...]}`, 127 outer rings, 2-decimal degrees). Do not edit it.
Pattern to copy for style, docs and error handling: `crates/a2m-geo/src/lib.rs` (already merged: `parse_feed`, `map_pins`).

## Why

Wayfinder ticket "Fleet geo map": the first drawing is a flat world map on the GPUI canvas. Everything the canvas needs
that is not painting belongs here, GPUI-free and unit-tested: where a lat/lon lands on screen, the land outlines to
fill, and the curved paths a run travels (you to edge to origin). The front-end only draws what these functions return.

## What to build

1. `crates/a2m-geo/src/lib.rs`: add exactly `pub mod arc; pub mod flat; pub mod land;` (declarations only; keep every
   existing item and its behaviour unchanged).
2. `src/flat.rs`, equirectangular projection (longitude maps linearly to x, latitude linearly to y):
   - `#[derive(Debug, Clone, Copy, PartialEq)] pub struct FlatProjection { pub width: f32, pub height: f32 }` and
     `pub fn new(width: f32, height: f32) -> Self`.
   - `pub fn project(&self, lat: f64, lon: f64) -> (f32, f32)`: lon -180..180 maps to x 0..width, lat 90..-90 maps to
     y 0..height (north is up). Inputs outside the range are clamped, never NaN for finite input.
   - `pub fn unproject(&self, x: f32, y: f32) -> (f64, f64)` returns `(lat, lon)`; round-trips `project` within 1e-3 degrees.
   - `#[derive(Debug, Clone, PartialEq)] pub struct ScreenPin { pub pin: crate::MapPin, pub x: f32, pub y: f32 }` and
     `pub fn screen_pins(&self, pins: &crate::MapPins) -> Vec<ScreenPin>` (same order as `pins.pins`).
3. `src/land.rs`:
   - `pub struct Land { pub polygons: Vec<Vec<(f64, f64)>> }` where each point is `(lat, lon)` (note the order: lat first,
     matching the rest of the crate).
   - `pub fn land() -> &'static Land`: parse `include_str!("../data/land-110m.json")` once with `std::sync::OnceLock`;
     use `serde_json` (already a dependency; add a private `#[derive(Deserialize)]` helper type). If parsing ever fails,
     return an empty `Land` (never panic: no `unwrap`/`expect` in non-test code).
   - `pub fn flat_outline(&self, projection: &crate::flat::FlatProjection) -> Vec<Vec<(f32, f32)>>` on `Land`: each
     polygon projected to screen points in the same order.
4. `src/arc.rs`, great-circle paths:
   - `pub fn great_circle(from: (f64, f64), to: (f64, f64), steps: usize) -> Vec<(f64, f64)>`: points are `(lat, lon)`
     degrees along the shortest great-circle path, `steps + 1` points, first equals `from`, last equals `to` (exactly,
     not approximately). Use spherical linear interpolation on unit vectors. If the two points coincide, or are exactly
     antipodal, return `steps + 1` copies of `from`. `steps == 0` is treated as 1.
   - `pub fn flat_polyline(points: &[(f64, f64)], projection: &crate::flat::FlatProjection) -> Vec<Vec<(f32, f32)>>`:
     project the points and split into separate segments wherever consecutive longitudes differ by more than 180 degrees
     (the path crossed the date line), so a front-end never draws a line across the whole map. A path that never crosses
     returns one segment; empty input returns an empty vec.
5. `tests/flat.rs` (integration; no GPUI, no network, no file access beyond the embedded data), at least:
   - `projection_corners_and_center` (lat 90 lon -180 gives (0,0); lat -90 lon 180 gives (w,h); lat 0 lon 0 gives the centre).
   - `project_then_unproject_round_trips`.
   - `projection_clamps_out_of_range_input_without_nan`.
   - `screen_pins_keep_feed_order` (build `MapPins` by parsing the sample feed
     `include_str!("fixtures/fleet-map.v1.sample.json")` with `a2m_geo::parse_feed` then `map_pins`).
   - `land_has_plausible_polygons` (more than 100 polygons; every point lat in [-90,90], lon in [-180,180]).
   - `land_outline_matches_polygon_count_and_stays_inside_the_view`.
   - `great_circle_has_exact_endpoints_and_step_count`.
   - `great_circle_of_identical_points_is_constant`.
   - `a_great_circle_across_the_pacific_splits_in_two` (Tokyo (35.68, 139.69) to Los Angeles (34.05, -118.24),
     64 steps: `flat_polyline` returns exactly 2 segments, and the first segment starts at the Tokyo x).
   - `a_great_circle_inside_europe_is_one_segment` (London to Paris).

## Do not

Touch other crates, `app/`, GPUI, the data file or the fixture. Add dependencies. Use `unwrap`, `expect`, `panic!` or
`unsafe` in non-test code. Change any existing public item of the crate. Add time, network or file access.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p a2m-geo && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: all `a2m-geo` tests pass, clippy reports nothing, formatting is clean.
