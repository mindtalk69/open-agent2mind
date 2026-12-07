# Task: D7 - Projects

Plan: `oa2m-design` rev 1 (W3). Read first: `docs/spec/desktop-design-2026-12-06.md` (your screen's section, and its screenshot description),
`docs/spec/PRD.md` R21, `docs/spec/app-state-interface.md` **Amendment A1** (the selectors you read; do not change them), and the existing
pattern to copy: `app/src/views/plans.rs` (master-detail, selection by domain id, `StateEvent::Changed`) with its test `app/tests/plans.rs`.
Use your installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch from the network.

## Rules (all tasks)
- Edit only the files in `Files:`. Your view is a stub today: `app/src/views/projects.rs` already exists with `ProjectsView::new(&Entity<AppState>, window, cx)` and is wired
  into the shell; keep that constructor signature and the view id `view-projects` on the root element. Do not touch `views/mod.rs`, `state.rs`, `model.rs`, `theme.rs`, samples.
- Colours and sizes only from `cx.theme()` roles, `app.live()`/`radius_sm()` from `app/src/theme.rs` (trait `AppThemeExt`) and rem helpers; no hex, rgb, hsla or `px(` literals.
- Read-only product: no control may write. Omit Verify, Save, Replace key, Assign, Apply and similar; do not fake them.
- Selection is a domain id (`Option<SharedString>`), never a row index. Stable domain-derived ElementIds. No state mutation in `render`.
- Empty and offline states: keep last data, show text for missing values as an em dash. Text never colour alone. Sentence case copy.
- Test file `app/tests/projects.rs` (`#[gpui_kit::test]`) copies the include pattern of `app/tests/plans.rs` (`#[path]` includes of sample, state, model, theme as needed).
- Do not delete, weaken or `#[ignore]` tests. No new dependencies.

## How to verify
```bash
cargo test -p app --test projects
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/projects.rs
```
(the grep must find nothing.) Final note: say anything ambiguous you decided.

Files: app/src/views/projects.rs, app/tests/projects.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (a whole screen).

## Goal
Projects screen: one `DataTable` (`projects-table`), full width, small rows, read-only.
Columns: Project (monospace), Orchestrator (a neutral chip), Workers (count then up to three names then `+n`), Documents (four small marks S, I, L, G: text letter, present = foreground, missing = muted with `aria_label` "<name> missing"), Lanes ("Up to date", "<n> stale" in warning, "No lanes" muted), In Apply (text Yes/No; no toggle).
Header: title "Projects" and subtitle "Each project picks its workers and an orchestrator profile". Row selection by project name (single); a selected row shows a detail strip below the table (`project-detail`) listing all workers, docs and stale count as text. No checkboxes, no action bar.
Empty state: "No projects" with the next step text.

## Acceptance criteria
- [ ] Tests: 17 rows; agent2mind row shows 12 workers; bedool shows "1 stale"; a project with no workers shows "No lanes"; documents marks have aria labels for missing ones; selecting a row shows the detail strip with the project name; selection survives a state change.
