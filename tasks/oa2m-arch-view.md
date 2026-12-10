# Task: oa2m-arch T3 — Architecture view (canvas, selection, detail panel)

## Goal
Replace the Architecture placeholder with a real view: a project selector, a graph of that project's topology drawn from
`architecture::build_graph` + `architecture::layout`, node selection, and a detail panel. Read-only. Plan: `docs/spec/architecture-graph-plan.md`
(operator decisions 2026-12-10: A1+A2, one project selector, providers row included).

## Context
- Relevant files: `app/src/architecture.rs` (merged model: `ArchGraph`, `ArchNode`, `ArchTone`, `Placed`, `ArchLayout`, `NODE_W/H`, `GAP_*`; do not change),
  `app/src/views/mod.rs` (placeholder at `View::Architecture`; add `pub mod architecture;` and an `Entity<architecture::ArchitectureView>` field like `providers`),
  `app/src/state.rs` selectors `projects()`, `fleet()`, `providers()`, `notices()`, `status()`, event `StateEvent::Changed`.
- Pattern to copy: `app/src/views/providers.rs` (constructor `new(state: &Entity<AppState>, window, cx)`, subscribe to `StateEvent::Changed`, selection by domain id,
  empty/offline text, test-support ids, standalone-test theme include) and `app/tests/providers.rs` (`#[path]` includes, `open_*` helper, `#[gpui_kit::test]`).
- Skills to load: `gpui-kit` and `gpui-kit-design-guides`. Read the SKILL.md files first and list in your report which you loaded.
- Facts:
  - Layout is a pure function: `layout(&graph, viewport_width)`; nodes are fixed-size rounded rectangles. Draw edges first as straight or orthogonal lines between
    node centres/edges (from `graph.edges` and `ArchLayout.placed`), then nodes. Use GPUI `canvas`/paint for lines; nodes may be absolutely positioned divs
    (simplest, gives text, hit testing and test-support ids for free) inside a scrollable container sized to `ArchLayout.width/height`.
  - Colours only from `cx.theme()` tokens: Idle muted, Running accent/primary, Ok success, Failed danger; ring = danger border. No raw hex.
  - Node ids in the UI: `arch-node-<node.id>`; project selector id `arch-project`; detail panel id `arch-detail`; view id `view-architecture`.
  - Project selector: default first project (by `projects()` order); selection persists by project name across refreshes; if the selected project disappears fall back to the first.
  - Selecting a node (click or Enter on focus) shows its `detail` rows in a right panel (`DescriptionList`), `None` values render "—". Escape clears selection.
    Selection is by node id and survives rebuilds when the node still exists.
  - Empty states: no projects -> "No projects yet." ; offline with no data -> follow `providers.rs` wording; never invent values.
  - Rebuild graph on every `StateEvent::Changed`; do not recompute in `render` beyond layout for the current width.

## Scope
- In scope: new `app/src/views/architecture.rs`; `app/src/views/mod.rs` (module, field, constructor, `View::Architecture` arm only); new `app/tests/architecture_view.rs`.
- Out of scope — do NOT touch: `app/src/architecture.rs`, `state.rs`, `model.rs`, samples, `placeholder.rs`, other views and tests, `Cargo.toml`.

## Acceptance criteria
- [ ] Sample-data UI integration tests: view renders node ids for coordinators, lanes, agents, providers of the default project; switching project changes the node set;
      clicking a node shows its detail rows ("—" for `None`); Escape clears; selection survives a `StateEvent::Changed`; empty-project state text.
- [ ] Narrow width wraps bands (no horizontal overflow of nodes beyond the container width).
- [ ] Existing tests (incl. shell tests that reference the Architecture destination), clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- No new dependencies. Match existing code style; no unrelated refactors.
- If a shell test asserts the old placeholder text, update only that assertion and say so.
- Ambiguity: choose the simplest option and note it at the end of your output.
