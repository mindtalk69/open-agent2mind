# Task: T4 — Runs view: master table, resizable log under it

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

Files: Replace the sample-driven Live view with the Runs view from ui-design §3, reading from AppState. Keep the type name `LiveView`.
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
- Master: `DataTable` of `state.runs()`; columns State (`stage_label`), Agent, Type, Label, Elapsed (keep the existing `elapsed()` helper and its tests if any). Select by `Task.id`; first run is selected when none is. 
- Detail: log of the selected run from `state.log(&id)` in a `v_virtual_list`, following the tail unless the user scrolled up. Under the table, in a `v_resizable` split (https://gpui-kit.com/component/resizable.md); only the table and the log scroll.
- No in-view title (the sidebar says Runs). Root element id `view-runs`, table id `runs-table`, log id `run-log`.
- States: no runs → `Empty` titled `No runs yet` with description `Runs appear here when a worker starts.`; when `state.status()` is `Offline`/`Stale` keep rows and rely on the status bar (no blanking); selected run disappears → select the first run.
- State column shows text from `stage_label`; tone via `Badge` only for failed/blocked lifecycle, neutral otherwise.

## Specifics
- [ ] Selecting a run (by click or arrow keys) changes the log to that run's lines; a test asserts this through the UI.
- [ ] Selection survives a `StateEvent::Changed` by id.
- [ ] Empty state renders when the sample is replaced by zero runs (test may construct an empty AppState only via the public API; if impossible, say so).
- [ ] No `px(` literals except none; sizes from theme/rems.

## Acceptance criteria
runs
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app runs
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- Extra UI integration tests go in a new file `app/tests/.rs` (not shell.rs), with `#[gpui_kit::test]`, using `AppState::sample`. List that file in your final note.
- If ambiguous, choose the simplest option and say so in a note at the end.
