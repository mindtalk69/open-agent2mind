# Task: T7b — Cross-view UI integration test

Plan: `oa2m-phase1` revision 2. Read first: `docs/spec/ui-design.md` (§4 states, §5 keyboard path), `docs/spec/app-state-interface.md`
(contract; do not edit), `app/src/views/mod.rs` (Shell, ids, actions), and the existing tests `app/tests/shell.rs`, `app/tests/runs.rs`,
`app/tests/fleet.rs` (patterns to copy: window setup, `TestWindowExt`, `AppState::sample`).

## Rules
- gpui-kit guides, local copies (workers have NO network; never curl gpui-kit.com): `docs/reference/gpui-kit/coding-guides.md` (Testing strategy section), `docs/reference/gpui-kit/design-guides.md`.
- Tests only: you add one test file. You must NOT edit any file under `app/src/**`; if a test cannot pass without a source change, write the test, mark nothing `#[ignore]`, and describe the needed fix in the final note.
- Never delete, skip or weaken existing tests.

Files: app/tests/views.rs
Capabilities: Rust, gpui-kit UI tests. Impact: low.

## Goal
One test file that drives the whole Shell the way an operator does and asserts what is visible, using `#[gpui_kit::test]` and `AppState::sample`.

## Tests (each its own `#[gpui_kit::test]` fn)
1. `all_five_destinations_are_reachable`: trigger `ShowRuns`, `ShowFleet`, `ShowPlans`, `ShowAssessments`, `ShowCoordination` (same mechanism as `app/tests/shell.rs`) and assert the root element id of each view (`view-runs`, `view-fleet`, `view-plans`, `view-assessments`, `view-coordination`) is present after its action and the previous one is not.
2. `selecting_a_run_changes_the_log`: on Runs, select the second run; assert the log's `aria_label` is `Log for <that run id>` (pattern in `app/tests/runs.rs`).
3. `selection_survives_a_state_change`: select a plan on Plans and an assessment on Assessments, emit a state change (see `app/tests/state.rs` / `runs.rs` for how), assert both selections are unchanged.
4. `offline_keeps_the_data_on_screen`: set the connection status to Offline via the AppState API, assert the Runs table rows are still present and the status bar text contains `Offline`.
5. `window_sits_under_root` (design finding D-09): assert the window's root view is gpui-kit `Root` (look at `app/src/main.rs` for how the window is opened and at `docs/reference/gpui-kit/coding-guides.md` "Bootstrap and root ownership"); if the test harness opens the Shell without `Root`, assert what `main.rs` does through the same helper it uses.

## Acceptance criteria
- [ ] `cargo test -p app --test views` passes with 5 tests; no `#[ignore]`.
- [ ] `git diff --stat` shows only `app/tests/views.rs`.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass

## How to verify
```bash
cargo test -p app --test views
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Do not touch `app/src/**`, `crates/**`, `docs/**`, `.github/**`, other test files.
- If a step is ambiguous, choose the simplest option and say so in a note at the end.
