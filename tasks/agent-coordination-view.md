# Task: T6c — Coordination view: inbox list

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

Files: app/src/views/coordination.rs, app/tests/coordination.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate.

## Goal
Replace the stub Coordination view with the inbox list reading `state.coordination()` (`CoordinationEntry { id, at, summary }`). Keep `CoordinationView::new` unchanged.

## Specifics
- Use `List` or `DataTable` (read docs/reference/gpui-kit/list.md and data-table.md; the design guide says a list for heterogeneous items). Newest first by `at`; each row shows time and summary. No detail pane (the payload is untyped, ui-design §3). Stable ids from `entry.id`.
- Root id `view-coordination`, list id `coordination-list`. No in-view title.
- Empty: `Empty` titled `No coordination events`, description `Handoffs between Claude, Hermes and JEV appear here.`

## Acceptance criteria
- [ ] 3 sample entries render newest first (UI test); the empty text renders for an empty list.
- [ ] `mod.rs` is not changed.
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app --test coordination
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not edit `state.rs`, the contract, `crates/**`, `docs/**`, `.github/**`, or any other view file.
- UI integration tests go in the new file `app/tests/coordination.rs` (not shell.rs): `#[gpui_kit::test]`, using `AppState::sample`.
- If ambiguous, choose the simplest option and say so in a note at the end.
