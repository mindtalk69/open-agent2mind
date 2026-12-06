# Task: T6b — Assessments view: master-detail with stages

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

Files: app/src/views/assessments.rs, app/tests/assessments.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
Replace the stub Assessments view with master-detail reading `state.assessments()` (`AssessmentRow` from a2m-model; see `assessment_rows` and `AssessmentSummary` in a2m-api for the available fields). Keep `AssessmentsView::new` unchanged.

## Specifics
- Master `DataTable` (id, state label, project, task, JEV outcome if the row has it) selected by id; detail shows the stages the model exposes. Use only fields that exist in `a2m-api`/`a2m-model`; if one you want is missing, list it in your note instead of inventing it.
- Root id `view-assessments`, master `assessments-table`, detail `assessment-detail`. No in-view title.
- Empty: `Empty` titled `No assessments`, description `Assessments appear here when Hermes checks a task.`

## Acceptance criteria
- [ ] Master-detail selection works by id (UI test); the empty state renders.
- [ ] `mod.rs` is not changed.
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app --test assessments
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- UI integration tests go in the new file `app/tests/assessments.rs` (not shell.rs): `#[gpui_kit::test]`, using `AppState::sample`.
- If ambiguous, choose the simplest option and say so in a note at the end.
