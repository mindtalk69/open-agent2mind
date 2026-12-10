# Task: oa2m-arch S2b — Architecture map view on arch_model + arch_layout

## Goal
Rebuild `app/src/views/architecture.rs` so the Architecture screen renders the web Architecture map from
`arch_model::derive` (data) and `arch_layout::layout_map` (geometry), and delete the old A1 graph model it replaces.
Plan: `docs/spec/architecture-graph-plan.md` section 9, slice S2b. Motion (S3b) and fx (S4) are NOT part of this task.

## Context (read first)
- Skills: read the `gpui-kit` skill's Coding Guides and the `gpui-kit-design-guides` skill before writing UI. Never invent a GPUI
  or gpui-kit API: check the real source under `~/.cargo/registry/src/*/gpui-component-0.12.0` and `gpui-pre-0.3.15`.
- Data: `app/src/arch_model.rs` — `derive(ArchInput) -> ArchView` (fields: title, subtitle, stage, objective, summary_text, cards:
  Vec<AgentCard>, availability, execution, tasks, hermes: Hermes{card: RoleCard, order, returns, ...}, jev: RoleCard,
  reviewer: RoleCard, collaboration, blockers, handoffs, exception, overall: Overall{label, tone, detail}, active).
  `route_path(points, radius) -> Vec<RouteSeg>` with `RouteSeg::{Move, Line, Quad(ctrl, to)}`.
- Geometry: `app/src/arch_layout.rs` (merged, do not change) — `fit_cols`, `layout_map(&[&str], cols) -> MapLayout`
  {width, height, shell, panels: [(CommandPanel, Rect); 4], cards: Vec<(String, Rect)>, gate, edges: Vec<MapEdge>, labels},
  `hit_test`, `ROUTE_RADIUS`.
- State accessors (already in `app/src/state.rs`, do not change): `raw_state()`, `live_coordination()`, `has_live_snapshot()`,
  `last_sync_at()`, `status() -> ConnectionStatus`, `runs() -> Vec<&Task>`, `projects()`, `is_loading()`.
- Visual reference (read-only): agent2mind `public/app.js` `renderArchMap` L3842, `archAgentCard` L2964,
  `archOrchestratorHtml` L3196, `archGateHtml` L3770, `drawArchEdges` L8576.
- Current file to replace: `app/src/views/architecture.rs` (keep its patterns: `cx.subscribe_in(state, ...)` refresh,
  project `Select`, `on_prepaint` width measurement with `window.defer`, Escape clears selection, `test_support()`/`test_text`).

## What to build
1. **Module wiring.** In `views/architecture.rs` use `crate::arch_model` and `crate::arch_layout` in normal builds, and under
   `#[cfg(test)]` declare `#[path = "../arch_model.rs"] mod arch_model;` and `#[path = "../arch_layout.rs"] mod arch_layout;`
   (same pattern as the existing `graph`/`theme` shims; `arch_layout` imports `super::arch_model`, so both must be siblings).
2. **Input.** `ArchInput { state: raw_state(), tasks: &runs(), coordination: live_coordination(), project: selected name,
   freshness, now_ms: SystemTime::now() as ms }`. Freshness: `None` unless `has_live_snapshot()`; otherwise status
   Live|Polling → `Freshness::Live`, Stale → `Stale`, Connecting|Reconnecting{..} → `Reconnecting`, Offline|AuthFailed →
   `Disconnected`, paired with `last_sync_at().is_some()`. Put this mapping in a `pub(crate) fn freshness_for(status, has_snapshot,
   synced) -> Option<(Freshness, bool)>` so it is unit-testable.
3. **Layout.** `cols = fit_cols(canvas_width, cards.len())`; `layout_map(card ids in ArchView order, cols)`. Recompute on
   rebuild and when the measured width changes.
4. **Header.** Title "Architecture"; `view.subtitle` in muted text; keep the "Offline · Showing last available data" line and the
   project `Select` (id `arch-project`); a stage/overall strip: `view.stage.label` and `view.overall.label` coloured by tone.
5. **World.** A scrollable (both axes) container with a fixed-size `layout.width × layout.height` child:
   - a `canvas` painting every `MapEdge` as `route_path(points, ROUTE_RADIUS)` with `PathBuilder::stroke` (`Move` → `move_to`,
     `Line` → `line_to`, `Quad(ctrl, to)` → `curve_to(to, ctrl)`); dispatch edges `theme.border`, result edges
     `theme.border.opacity(0.6)`; edges of the selected card in `theme.primary` and thicker; others dimmed while one is selected;
     the two edge labels from `layout.labels` ("assignment · Hermes", "result · review") in small muted text;
   - four command panels absolutely positioned at `layout.panels` (ids `arch-panel-orchestrator|hermes|jev|reviewer`):
     role name, state label, detail; Orchestrator shows `objective`/`overall`, Hermes `hermes.card`, JEV `jev`, Reviewer
     `reviewer`; border/accent coloured by tone;
   - one card per agent at `layout.cards` (id `arch-card-<agent id>`): agent id, lane, model, state label (`CardState`),
     `task`, `reason`, progress label if any; accent by state;
   - the review gate at `layout.gate` (id `arch-gate`): "Review gate", `reviewer.state_label`, awaiting-review count from
     `execution` when present.
   Tone → theme token, as one `fn tone_color(Tone, &Theme) -> Hsla`: Cyan→`cyan`, Violet→`magenta`, Mint→`success`,
   Amber→`warning`, Coral→`danger`, Idle→`muted_foreground`. No raw hex/rgb.
6. **Selection + inspector.** Panels, cards and the gate are keyboard-focusable buttons/elements (stable ids derived from the
   agent id / panel kind, never list indexes). Click or Enter selects; Escape clears. The selected item opens a detail panel
   (`DescriptionList`, id `arch-detail`) beside the world, stacked below it when narrow (< 50 rem, existing rule). Selection
   survives refresh while the item still exists.
7. **States kept.** Loading skeleton (`architecture-loading`) while no project and `is_loading()`; "No projects yet." otherwise;
   a project with zero agent cards shows the shell + gate and a muted "No agents assigned in this project." line.
8. **Remove the old graph.** Delete `app/src/architecture.rs` and `app/tests/architecture.rs` (their behaviour is replaced), remove
   `mod architecture;` from `app/src/main.rs`, and the `graph` shim + `edge_points`/`edge_emphasis`/`EdgeEmphasis`/`Placed`
   re-exports from the view.

## Acceptance criteria
- [ ] Renders from `arch_model::derive` + `arch_layout::layout_map`; no reference to the old `architecture` module remains.
- [ ] `app/tests/architecture_view.rs` rewritten (keep its `#[gpui_kit::test]` + `TestWindowExt` harness and the sample state) and
      covering: `freshness_for` (every status, with/without snapshot, synced flag); `tone_color` for every tone; default project
      renders the four panels, one `arch-card-*` per agent and `arch-gate`; switching project changes the cards; click and keyboard
      Enter select a card and open `arch-detail`, Escape closes it; selection survives a refresh; project reordering/disappearance
      fallback; loading skeleton; "No projects yet."; offline line; narrow width stacks the detail below the world.
- [ ] Every other test crate that includes `src/views/mod.rs` still compiles and passes unchanged (they do not need edits; if one
      does, stop and report instead of editing it).
- [ ] `cargo test --workspace`, clippy `-D warnings`, `fmt --check` pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/views/architecture.rs, app/tests/architecture_view.rs, app/src/main.rs, app/src/architecture.rs (delete),
  app/tests/architecture.rs (delete)
- Do not change `arch_model.rs`, `arch_layout.rs`, `arch_motion.rs`, `state.rs`, `theme.rs`, `views/mod.rs`. gpui-kit =0.12.0 only;
  no new dependencies. Domain logic stays in arch_model/arch_layout; the view only maps data to elements.
- Ambiguity: choose the simplest option faithful to this brief and the web view, and list it at the end of your output.
