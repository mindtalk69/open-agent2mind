# Task: T4 — Runs view: master table, resizable log under it

Plan: `oa2m-phase1` revision 2. Read first: `docs/spec/ui-design.md` (§3 view, §4 states, §6 lexicon),
`docs/spec/app-state-interface.md` (contract; do not edit), `app/src/state.rs` (AppState, merged), `app/src/views/mod.rs`
(Shell, merged) and `app/src/views/assessments.rs` (a finished example of a view that follows the contract).

## Rules
- gpui-kit guides, local copies (workers have NO network; never curl gpui-kit.com): `docs/reference/gpui-kit/design-guides.md`, `docs/reference/gpui-kit/coding-guides.md`.
- Colours and spacing from `cx.theme()` and its scale; no hex/rgb, no new pixel literals. `Button` only for commands (never a selectable row).
- Stable `ElementId`s from domain ids, never list indexes. No state mutation or network in `render`.
- Sentence case, no terminal period on labels; status never by colour alone.
- Empty state with `Empty` (`docs/reference/gpui-kit/empty.md`). Read the local component page
  (`docs/reference/gpui-kit/<name>.md`: data-table, resizable, empty, list, sidebar, status-bar, badge, group-box, description-list) before using a method; never invent an API.
- Table selection: `DataTable::new(&state).row_selectable(true)`; subscribe to `TableEvent::SelectRow(ix)` and map `ix` to a domain id;
  keep the selected id (`Option<SharedString>`) in the view and re-resolve the row by id after every `StateEvent::Changed`.
- Constructor: `XView::new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self`.
- Shell wiring: where the Files line lists `app/src/views/mod.rs`, the ONLY change allowed there is the one `cx.new(|cx| ...View::new(...))`
  line in `Shell::new` for your view (pass `&state`). Neighbouring lines are edited by other tasks; touch nothing else.

Files: app/src/views/live.rs, app/src/views/mod.rs, app/tests/runs.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
Replace the sample-driven Live view with the Runs view from ui-design §3, reading from AppState. Keep the type name `LiveView`.

## Specifics
- Master: `DataTable` of `state.runs()`; columns State (`stage_label`), Agent, Type, Label, Elapsed (keep the existing `elapsed()` helper). Select by `Task.id`; the first run is selected when none is.
- Detail: log of the selected run from `state.log(&id)` in a `v_virtual_list`, following the tail unless the user scrolled up. It sits under the table in a `v_resizable` split (`docs/reference/gpui-kit/resizable.md`); only the table and the log scroll.
- No in-view title (the sidebar says Runs). Root id `view-runs`, table id `runs-table`, log id `run-log`.
- No runs: `Empty` titled `No runs yet`, description `Runs appear here when a worker starts.` When `state.status()` is Offline or Stale keep the rows (the status bar carries the state). If the selected run disappears, select the first.
- State column shows `stage_label` text; `Badge` only for failed or blocked lifecycle, neutral otherwise.

## Acceptance criteria
- [ ] Selecting a run (click or arrow keys) changes the log to that run's lines; a UI test asserts it.
- [ ] Selection survives a `StateEvent::Changed` by id.
- [ ] Empty state renders (if an empty AppState cannot be built through the public API, say so in your note).
- [ ] No `px(` literals.
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app --test runs
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- UI integration tests go in the new file `app/tests/runs.rs` (not shell.rs): `#[gpui_kit::test]`, using `AppState::sample`.
- If ambiguous, choose the simplest option and say so in a note at the end.
