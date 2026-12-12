# oa2m-geo-view-fix — make the Geo map view compile, pass clippy and fmt

Lane: UI (GPUI). Worker: aider (same worker, continue on branch `agent/aider/oa2m-geo-view`). Timeout: 15m.
Base: the head of `agent/aider/oa2m-geo-view` (6060c62). Original brief: `tasks/oa2m-geo-view.md` (still applies).

Files: app/src/views/geo.rs, app/src/views/mod.rs, app/src/geo_model.rs, app/tests/geo_view.rs, app/tests/geo_model.rs, app/tests/shell.rs

## What is wrong (from `cargo build -p app --tests` on your branch)

1. `no method named small found for Button` (geo.rs ~196): add `Sizable` to the `gpui_kit::component` imports (fleet.rs does: `ActiveTheme, Sizable`).
2. `no variant Img for Role` (geo.rs ~219): the roles used elsewhere are Group, List, ListItem, Region, Row, Status, Table, Article. Use `Role::Region`.
3. `no method on_prepaint for Observed<E>` (geo.rs ~228): that API does not exist. Do not feed the map size back into the view
   state from a prepaint hook. Instead: give the map `div` a size that needs no measurement
   (`.w_full().h(rems(...))` is NOT acceptable because it distorts the 2:1 map; use `.w_full()` plus `.aspect_ratio(2.0)` if
   gpui-kit's `Styled` has it — search `~/.cargo/registry/src/*/gpui-kit-0.12.0` and `gpui-fast-0.1.20` for the real name — and `.max_h(...)`
   derived from `window.viewport_size().height * 0.6`), draw with `canvas(|bounds, _, _| bounds, move |_, bounds, window, _| { ... })`
   exactly like `architecture.rs` does (line ~1304), and build the scene INSIDE the paint closure from `bounds.size`.
   Cache it so painting does not rebuild every frame: share an `Rc<RefCell<Option<((u32, u32), GeoScene)>>>` (rounded width/height as key)
   between the view and the closure, rebuilt only when the key changes. Remove `scene_size`/`map_height` view fields that this makes pointless.
   The summary line ("{pins} pins · ...") must still be correct: compute it from `GeoScene::build(feed, 1000.0, 500.0)` once per load, not from the painted scene.
4. `unresolved import crate::geo_model` (geo.rs line 12, and mod.rs line ~246) in test crates that include `src/views/mod.rs` by path (shell, views, design, ...): 
   copy the pattern `architecture.rs` uses at the top of the file for its arch modules:
   `#[cfg(not(test))] use crate::geo_model;` plus `#[cfg(test)] #[path = "../geo_model.rs"] #[allow(clippy::duplicate_mod, reason = "Standalone shell tests do not declare the root geo model.")] pub(crate) mod geo_model;`.
   In `views/mod.rs` do not name `crate::geo_model` at all: add `pub fn from_env(window: &mut Window, cx: &mut Context<Self>) -> Self` to `GeoView`
   (calls `geo_model::feed_path_from_env()` then `Self::new`) and call `geo::GeoView::from_env(window, cx)`.
   In `app/tests/geo_view.rs`, drop the separate `#[path] mod geo_model;` include if `geo.rs` now brings its own, and reach items through `geo::geo_model::...` (make that module `pub(crate)`).
5. `cargo fmt` diffs in geo.rs, mod.rs and tests/geo_view.rs: run `cargo fmt` and keep the result.
6. Clippy `constant FEED_ENV is never used` in a test crate that includes `geo_model.rs`: where a test crate includes that file and does not use every item,
   put `#[allow(dead_code, reason = "Test crate includes the whole model.")]` on that `mod geo_model;` line in the test file (tests/geo_model.rs).

## Do not

Change behaviour outside what is listed, add dependencies, animation, timers or `request_animation_frame`, or touch other files.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test -p app --test geo_view --test shell --test geo_model && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: all pass, no warnings, formatting clean. Then run `cargo test --workspace` and report the passed count.
