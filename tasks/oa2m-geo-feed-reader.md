# oa2m-geo-feed-reader — a GPUI-free reader for the fleet-geo-mcp `fleet_map` feed

Lane: core (Rust). Worker: codex (`gpt-6.1-sol`). Timeout: 15m. Base: main + this brief.

Files: Cargo.toml, Cargo.lock, crates/a2m-geo/Cargo.toml, crates/a2m-geo/src/lib.rs, crates/a2m-geo/tests/feed.rs

The fixture `crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json` already exists (copied from fleet-geo-mcp, a valid
schema-v1 feed with one EDGE, one ORIGIN, one LOCAL pin and one unresolved lane). Do not edit it. The contract it
follows is documented in `/home/orca/projects/fleet-geo-mcp/docs/FLEET_MAP.md` (read it).

## Why

The geo map (wayfinder ticket "Fleet geo map") draws pins from fleet-geo-mcp's `fleet_map` feed. The Core must read and
validate that file and hand the front-end ready-to-draw rows. No GPUI, no network, no async: pure functions.

## What to build

1. Add `"crates/a2m-geo"` to `[workspace] members` in the root `Cargo.toml`, and
   `a2m-geo = { path = "crates/a2m-geo" }` under `[workspace.dependencies]`.
2. `crates/a2m-geo/Cargo.toml`: package `a2m-geo`, description "Reader and view model for the fleet-geo-mcp fleet_map feed",
   `edition/rust-version/license/publish.workspace = true`, dependencies `serde.workspace = true`,
   `serde_json.workspace = true`. Nothing else (no thiserror, no chrono).
3. `crates/a2m-geo/src/lib.rs` (pattern to copy for style and doc comments: `crates/a2m-model/src/lib.rs`):
   - `pub const SUPPORTED_SCHEMA_VERSION: u64 = 1;`
   - `#[derive(Debug, PartialEq)] pub enum FeedError { Json(String), UnsupportedSchema(u64) }` with `std::fmt::Display`
     and `std::error::Error` implemented by hand.
   - `pub struct FleetMap` (serde `Deserialize`, `Debug`, `Clone`): `schema_version: u64`, `generated_at: String`,
     `lanes_source: Option<String>`, `layers: Layers`, `lanes: Vec<LaneCard>`, `summary: Summary`. Use
     `#[serde(rename_all = "camelCase")]` and `#[serde(default)]` so missing optional keys do not fail and unknown keys are
     ignored (never `deny_unknown_fields`).
   - `Layers { edge: Vec<RawPin>, origin: Vec<RawPin>, local: Vec<RawPin>, unresolved: Vec<Unresolved> }` (`local` defaults
     to empty: older feeds lack it).
   - `RawPin` holds only what the reader needs, all optional except lane/lat/lon: `lane: String`, `model: Option<String>`,
     `host: Option<String>`, `lat: f64`, `lon: f64`, `place: Option<String>`, `country: Option<String>`,
     `precision: Option<String>`, `confidence: Option<String>`, `basis: Option<String>`, `observed_at: Option<String>`,
     `stale: Option<bool>`.
   - `Unresolved { lane: String, model: Option<String>, next_probe: Option<String>, stale: Option<bool> }`;
     `LaneCard { lane: String, model: Option<String>, stale: Option<bool> }`; `Summary` with the counts as
     `Option<u64>` (`total_lanes`, `edge_pins`, `origin_pins`, `local_pins`, `unresolved_origin`, `stale_lanes`).
   - `pub fn parse_feed(json: &str) -> Result<FleetMap, FeedError>`: invalid JSON gives `Json`; a `schema_version` other than
     `SUPPORTED_SCHEMA_VERSION` gives `UnsupportedSchema(v)` (check the version first so an unknown future shape reports the
     version, not a field error: parse to `serde_json::Value`, read `schemaVersion`, then deserialize).
   - View model: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Plane { Edge, Origin, Local }`;
     `pub struct MapPin { pub lane: String, pub model: Option<String>, pub plane: Plane, pub lat: f64, pub lon: f64,
     pub place: Option<String>, pub solidity: f32, pub dimmed: bool }`.
   - `pub fn map_pins(feed: &FleetMap) -> MapPins` where `pub struct MapPins { pub pins: Vec<MapPin>, pub dropped: usize }`.
     Order: edge, then origin, then local, each in feed order. A raw pin whose `lat` is not in [-90,90] or `lon` not in
     [-180,180] (or not finite) is dropped and counted in `dropped`, never panics. `dimmed = stale.unwrap_or(false)`.
     `solidity` (how solid the pin is drawn; evidence strength, never hidden): EDGE 1.0 (measured); LOCAL 1.0;
     ORIGIN by `confidence`: "ANCHORED" 1.0, "CORROBORATED" 0.75, "INDICATED" 0.5, anything else or missing 0.5.
   - `pub struct UnresolvedRow { pub lane: String, pub model: Option<String>, pub hint: String, pub dimmed: bool }` and
     `pub fn unresolved_rows(feed: &FleetMap) -> Vec<UnresolvedRow>`: `hint` is `next_probe` or the fixed text
     `"No location evidence yet"` when absent.
4. `crates/a2m-geo/tests/feed.rs` (integration test; load the fixture with
   `include_str!("fixtures/fleet-map.v1.sample.json")`), at least these tests:
   - `the_sample_feed_parses` (schema 1, lanes_source present, one pin in each of edge/origin/local, one unresolved).
   - `map_pins_orders_edge_then_origin_then_local` (planes in that order, `dropped == 0`).
   - `origin_solidity_follows_confidence` (the sample's ANCHORED pin is 1.0; build 3 more via `parse_feed` of small inline
     JSON strings for CORROBORATED 0.75, INDICATED 0.5 and missing confidence 0.5).
   - `a_stale_pin_is_dimmed_not_dropped`.
   - `out_of_range_coordinates_are_dropped_and_counted` (inline JSON with lat 91 and lon 181 pins plus one good pin).
   - `an_unsupported_schema_version_is_an_error` (`UnsupportedSchema(2)`), `invalid_json_is_an_error`.
   - `a_feed_without_a_local_layer_still_parses` (inline JSON with no `layers.local` key, `schemaVersion` 1).
   - `unresolved_rows_carry_the_hint_or_a_default`.

## Do not

Touch any other crate, `app/`, GPUI or the fixture. Add dependencies beyond the two workspace ones. Use `unwrap()` in
`src/lib.rs` (tests may). Use `unsafe`. Add network, file or time access: the crate takes a `&str` and returns values.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p a2m-geo && cargo clippy -p a2m-geo --all-targets -- -D warnings && cargo fmt --check
```

Expected: all `a2m-geo` tests pass, no clippy warnings, formatting clean.
