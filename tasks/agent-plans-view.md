# Task: T6a — Plans view: master-detail with task table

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

Files: Replace the Button-row Plans view (design finding D-02, D-08) with master-detail reading `state.plans()` and `state.plan(id)`. Keep the type name `PlansView`.
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
- Master: `DataTable` of `PlanRow` (id, state label, project, revision, counts) selected by plan id; detail on the right in a `h_resizable` split.
- Detail: objective text, then a `DataTable` of the plan's tasks (id, state, agent, attempt) — aligned columns, `—` for a missing agent.
- Root id `view-plans`, master `plans-table`, detail id `plan-detail`. No in-view title. No `Button` rows.
- Empty → `Empty` titled `No plans` with description `Plans appear here when the orchestrator saves one.`

## Specifics
- [ ] Selecting another plan updates the detail and task table (UI test); selection by id survives `StateEvent::Changed`.
- [ ] Zero uses of `Button` in this file.

## Acceptance criteria
plans
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app plans
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- Extra UI integration tests go in a new file `app/tests/.rs` (not shell.rs), with `#[gpui_kit::test]`, using `AppState::sample`. List that file in your final note.
- If ambiguous, choose the simplest option and say so in a note at the end.
