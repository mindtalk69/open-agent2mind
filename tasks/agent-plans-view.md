# Task: T6a — Plans view: master-detail with task table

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

Files: app/src/views/plans.rs, app/src/views/mod.rs, app/tests/plans.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
Replace the Button-row Plans view (ui-design findings D-02, D-08) with master-detail reading `state.plans()` and `state.plan(id)`. Keep the type name `PlansView`.

## Specifics
- Master: `DataTable` of `PlanRow` (id, state label, project, revision, counts) selected by plan id; detail on the right in an `h_resizable` split.
- Detail: the objective text, then a `DataTable` of the plan's tasks (id, state, agent, attempt), aligned columns, `—` for a missing agent.
- Root id `view-plans`, master `plans-table`, detail id `plan-detail`. No in-view title. No `Button` rows.
- Empty: `Empty` titled `No plans`, description `Plans appear here when the orchestrator saves one.`

## Acceptance criteria
- [ ] Selecting another plan updates the detail and task table (UI test); selection by id survives `StateEvent::Changed`.
- [ ] No use of `Button` in this file.
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app --test plans
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- UI integration tests go in the new file `app/tests/plans.rs` (not shell.rs): `#[gpui_kit::test]`, using `AppState::sample`.
- If ambiguous, choose the simplest option and say so in a note at the end.
