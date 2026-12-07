# Task: D5 - Fleet list and detail

Plan: `oa2m-design` rev 1 (W3). Read first: `docs/spec/desktop-design-2026-12-06.md` (your screen's section, and its screenshot description),
`docs/spec/PRD.md` R21, `docs/spec/app-state-interface.md` **Amendment A1** (the selectors you read; do not change them), and the existing
pattern to copy: `app/src/views/plans.rs` (master-detail, selection by domain id, `StateEvent::Changed`) with its test `app/tests/plans.rs`.
Use your installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch from the network.

## Rules (all tasks)
- Edit only the files in `Files:`. Your view is a stub today: `app/src/views/fleet.rs` already exists with `FleetView::new(&Entity<AppState>, window, cx)` and is wired
  into the shell; keep that constructor signature and the view id `view-fleet` on the root element. Do not touch `views/mod.rs`, `state.rs`, `model.rs`, `theme.rs`, samples.
- Colours and sizes only from `cx.theme()` roles, `app.live()`/`radius_sm()` from `app/src/theme.rs` (trait `AppThemeExt`) and rem helpers; no hex, rgb, hsla or `px(` literals.
- Read-only product: no control may write. Omit Verify, Save, Replace key, Assign, Apply and similar; do not fake them.
- Selection is a domain id (`Option<SharedString>`), never a row index. Stable domain-derived ElementIds. No state mutation in `render`.
- Empty and offline states: keep last data, show text for missing values as an em dash. Text never colour alone. Sentence case copy.
- Test file `app/tests/fleet.rs` (`#[gpui_kit::test]`) copies the include pattern of `app/tests/plans.rs` (`#[path]` includes of sample, state, model, theme as needed).
- Do not delete, weaken or `#[ignore]` tests. No new dependencies.

## How to verify
```bash
cargo test -p app --test fleet
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/fleet.rs
```
(the grep must find nothing.) Final note: say anything ambiguous you decided.

Files: app/src/views/fleet.rs, app/tests/fleet.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (a whole screen).

## Goal
Rebuild `FleetView` (keep the struct name and constructor) as list + detail, replacing the old strip. The existing sortable `DataTable` code and its tests are the pattern; update tests to the new columns, keep each test's intent (selection by id survives reorder, sort by header, empty state, state changes).
- Header: page title "Fleet" and subtitle "<n> agents - coordinators are observed, never dispatched".
- Filter tabs `All n`, `Ready n`, `Drift n`, `Needs setup n` (counts from `FleetRow.status`) and a filter input (agent, lane or model, case-insensitive) above the list.
- List (`fleet-table`): columns Agent (monospace), Status (text with a dot: Ready success, Model drift warning, Needs setup danger), Lane, Model (monospace), Provider, Merged - 7 d (`done/total` or em dash). `h_resizable` split: list left, detail right (`fleet-detail`).
- Detail for the selected agent: name and lane; Model (read-only text), Extra flags (`flags` or em dash), Provider order numbered list with "default" on the first and "fallback" on others, "Command Hermes will run" in a monospace block (`command` or em dash), "Last dispatches" from `state.recent_dispatches()` filtered by agent (time, work, result text).
- Selection by agent name; first row selected by default; filter that hides the selected row selects the first visible row.

## Acceptance criteria
- [ ] Updated `app/tests/fleet.rs` passes with: 17 rows under All, 13 under Ready, 2 under Drift, 2 under Needs setup; typing in the filter narrows the list; detail shows codex's command text; selection by id survives a state change; sort by Agent header works.
