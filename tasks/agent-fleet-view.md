# Task: T5 — Fleet view: agent table and coordinator strip

`docs/spec/app-state-interface.md` (contract; do not edit), `app/src/state.rs` (AppState, merged), `app/src/views/mod.rs`
(Shell, merged) and `app/src/views/assessments.rs` (a finished example of a view that follows the contract).
Rules (https://gpui-kit.com/docs/design-guides.md and /docs/coding-guides.md): colours and spacing from `cx.theme()` and its
scale, no hex/rgb and no new pixel literals; `Button` only for commands (never as a selectable row); stable `ElementId`s from
domain ids, never list indexes; no state mutation or network in `render`; sentence case, no terminal period on labels;
status never by colour alone; empty state with `Empty` (https://gpui-kit.com/component/empty.md). Fetch the component page
(`https://gpui-kit.com/component/<name>.md`, e.g. `data-table`, `resizable`, `list`, `badge`) before using a method; never invent an API.
Table selection: `DataTable::new(&state).row_selectable(true)`; subscribe to `TableEvent::SelectRow(ix)` and map `ix` to a
domain id; keep the selected id (`Option<SharedString>`) in the view and re-resolve the row by id after every `StateEvent::Changed`.
The shell wiring line in `app/src/views/mod.rs` `Shell::new` for your view is the ONLY change allowed in that file: change
the one `cx.new(|cx| ...View::new(...))` line to pass `&state`. Another task edits a neighbouring line; keep your edit to that one line.
Constructor: `XView::new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self`.

Files: Rework the Fleet view to read `state.fleet()`. Keep the type name `FleetView`.
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
- `DataTable` columns Agent, Model, Lane, Ready, Busy, Provider; Ready and Busy render the text `Yes`/`No` (never colour alone), numeric-free so no tabular figures needed. Sorting by Agent and Lane (header click), reversible.
- Above it a coordinator strip for `Claude`, `Hermes`, `JEV` (ui-design §3): one `GroupBox` or plain row with each name and `No data` for now (AppState has no coordinator times yet; do not invent a field).
- Root id `view-fleet`, table id `fleet-table`. No in-view title.
- Empty fleet → `Empty` titled `No agents` with description `Agents appear here when agent2mind reports a fleet.`

## Specifics
- [ ] 8 sample rows render; Ready/Busy show Yes/No; sorting by Agent reverses on second click (UI test).
- [ ] Strip shows three coordinators with `No data`.

## Acceptance criteria
fleet
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app fleet
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- Extra UI integration tests go in a new file `app/tests/.rs` (not shell.rs), with `#[gpui_kit::test]`, using `AppState::sample`. List that file in your final note.
- If ambiguous, choose the simplest option and say so in a note at the end.
