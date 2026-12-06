# Task: T6b — Assessments view: master-detail with stages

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

Files: Replace the stub Assessments view with master-detail reading `state.assessments()` (`AssessmentRow` from a2m-model; see `assessment_rows` and the `AssessmentSummary` type in a2m-api for the fields available). Keep `AssessmentsView::new` unchanged.
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
- Master `DataTable` (id, state label, project, task, JEV outcome if the row has it) selected by id; detail shows the stages the model exposes. Use only fields that exist in `a2m-api`/`a2m-model`; if a field you want is missing, list it in your note instead of inventing it.
- Root id `view-assessments`, master `assessments-table`, detail `assessment-detail`. No in-view title.
- Empty → `Empty` titled `No assessments` with description `Assessments appear here when Hermes checks a task.`

## Specifics
- [ ] Master-detail selection works by id (UI test); empty state renders text above.
- [ ] No change to `mod.rs`.

## Acceptance criteria
assessments
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app assessments
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- Extra UI integration tests go in a new file `app/tests/.rs` (not shell.rs), with `#[gpui_kit::test]`, using `AppState::sample`. List that file in your final note.
- If ambiguous, choose the simplest option and say so in a note at the end.
