# oa2m-geo-view — the "Geo map" tab: a static flat world map painted from the fleet-geo-mcp feed

Lane: UI (GPUI). Worker: aider (`azure/gpt-5.5`). Timeout: 15m. Base: main + this brief.

Files: app/src/views/geo.rs, app/src/views/mod.rs, app/src/geo_model.rs, app/tests/geo_view.rs, app/tests/shell.rs

Stack rule: gpui-kit `=0.12.0` only (no other UI crate, no new dependency). No agent logos. Pattern to copy: the canvas
paint in `app/src/views/architecture.rs` (`canvas(prepaint, paint)`, `PathBuilder::stroke`, `window.paint_path`, the
`circle()` quad helper near line 251, theme tokens resolved BEFORE the closure) and the view shell in
`app/src/views/tooling.rs` (`test_support()`, `test_text`, header block, `cx.theme()`). The model is already merged:
`app/src/geo_model.rs` (`GeoScene::build`, `load_feed`, `feed_path_from_env`). Do not change its behaviour.

## Why

The operator wants a first thing to look at on Windows: a flat world map showing where each model runs, drawn from the
feed fleet-geo-mcp writes (`node server.mjs --feed-out <path>`). This slice is static: no animation, no timers, no
`request_animation_frame`. Movement comes after the operator has seen the map.

## What to build

1. `app/src/views/geo.rs`: `pub struct GeoView` implementing `Render`, and
   `pub fn new(feed_path: Option<std::path::PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self`.
   - Holds the path and a private `Feed` enum `{ NotConfigured, Failed(String), Ready(a2m_geo::FleetMap) }`; `new` loads
     once through `geo_model::load_feed`. A "Reload" `Button` (kit `Button`, `.small()`, label "Reload", enabled only when
     a path is set) loads again and `cx.notify()`s.
   - Layout (`v_flex`, `id("view-geo")`, `.test_support()`, `size_full().min_h_0().min_w_0()`, same background and text
     colour as Tooling): a header with title "Geo map" (`text_xl().font_semibold()`), a muted subtitle
     "Where each model runs. EDGE is where the connection ends near you; ORIGIN is where the model runs; LOCAL is a position you set.",
     and a status line; then the map; then a legend; then the unresolved list.
   - Status line text (use `test_text` so tests can read it): NotConfigured:
     "Set A2M_GEO_FEED to a fleet-map.json written by fleet-geo-mcp (node server.mjs --feed-out <path>)"; Failed(msg): the
     message (already short); Ready: `"{pins} pins · {unresolved} not located · generated {generated_at}"` (+ `" · {n} skipped"`
     only when `dropped_pins > 0`).
   - The map is a `div().id("geo-map").test_support()` with a fixed 2:1 aspect: width = available width (use a
     `canvas` for bounds like architecture.rs and build the scene in the paint closure from the bounds size, caching the last
     `(width,height)` and scene in the view), height = width / 2, never taller than 60% of the window height. Paint, in
     order: ocean (`theme.group_box`), land polygons (`PathBuilder::fill`, `theme.muted` at alpha 0.5, with a 1px stroke of
     `theme.border`), graticule lines every 30 degrees (`theme.border` at alpha 0.25), arcs (stroke 1.5px, `theme.primary`
     at the arc's `alpha`; paint every segment), then pins on top: Edge = ring (stroked circle radius 5, `theme.primary`),
     Origin = filled circle radius 5 (`theme.success`), Local = filled square 9px (`theme.warning`); each at the pin's
     `alpha`. Resolve all theme colours before the closure.
   - Legend: three small chips (marker + label "Edge", "Origin", "Local") and a muted note "Fainter means weaker evidence or older data."
   - Unresolved list: heading "Not located" and one row per `SceneRow`: lane name (`test_text`) and its hint (muted;
     the whole row at 0.5 opacity when `dimmed`). When there are none, the muted text "Every lane has a location."
     Hidden while NotConfigured or Failed.
   - Accessibility: the map `div` has `role(Role::Img)` (or the closest role in the kit's `Role`) and an
     `aria_label` "World map with {n} located pins".
2. `app/src/views/mod.rs`: `mod geo;` (alphabetical), `View::Geo`, a `geo: Entity<geo::GeoView>` field created in `Shell::new`
   with `geo::GeoView::new(crate::geo_model::feed_path_from_env(), window, cx)`, the content arm in `render`, and a sidebar
   item right after Architecture: `(View::Geo, "nav-geo", "Geo map", IconName::Map)` (`map.svg` is in the kit's default
   icon set). NO new keyboard shortcut and NO new `actions!` entry.
3. `app/src/geo_model.rs`: remove the `#![allow(dead_code)]` line if clippy stays clean without it; if some model item is
   still unused, keep the allow and say which in your final message.
4. `app/tests/shell.rs`: add `"nav-geo"` after `"nav-architecture"` and `"geo"` after `"architecture"` in the two lists of
   `sidebar_switches_views`; keep every other assertion.
5. `app/tests/geo_view.rs` (copy the structure of `app/tests/tooling.rs`: `#[path]` includes of `src/theme.rs`,
   `src/geo_model.rs`, `src/views/geo.rs`, `#[gpui_kit::test]`, `open_window`, `texts`/`TestWindowExt`). Feeds are written to a
   file in `std::env::temp_dir()` (unique name per test, removed at the end) from
   `include_str!("../../crates/a2m-geo/tests/fixtures/fleet-map.v1.sample.json")`. Tests:
   - `not_configured_explains_how_to_set_the_feed` (None path: status text above, no "Not located" heading).
   - `a_missing_file_shows_a_short_failure` (path that does not exist: text starts with "cannot read").
   - `a_ready_feed_shows_the_summary_and_the_map` (summary text with the pin count of the sample, `find("geo-map")` visible, "Geo map" title).
   - `unresolved_lanes_are_listed_with_their_hint` (the sample's unresolved lane name and hint appear).
   - `reload_picks_up_a_changed_file` (write the sample, open, rewrite the file as the sample with `"layers"` reduced to
     empty arrays via string replace or a tiny `serde_json` edit, click or call reload, expect the new summary text).

## Do not

Add an animation, a timer or `request_animation_frame`. Add dependencies or touch any Cargo file. Touch `crates/`, other
views, `theme.rs`, or `geo_model.rs` beyond the dead_code line. Use `unwrap`/`expect`/`panic!` in non-test code. Use agent
logos. Invent a gpui-kit API: if a method is not in the files named above, search `~/.cargo/registry/src/*/gpui-kit-0.12.0`
or `gpui-component-0.12.0` for the real signature first.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test geo_view --test shell && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: the new view tests and the updated shell test pass, clippy reports nothing, formatting is clean.
