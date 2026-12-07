# Task: D8 - Tooling and Settings (Orchestrators)

Plan: `oa2m-design` rev 1 (W3). Read first: `docs/spec/desktop-design-2026-12-06.md` (your screen's section, and its screenshot description),
`docs/spec/PRD.md` R22, `docs/spec/app-state-interface.md` **Amendment A1** (the selectors you read; do not change them), and the existing
pattern to copy: `app/src/views/plans.rs` (master-detail, selection by domain id, `StateEvent::Changed`) with its test `app/tests/plans.rs`.
Use your installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch from the network.

## Rules (all tasks)
- Edit only the files in `Files:`. Your view is a stub today: `app/src/views/tooling.rs` already exists with `ToolingView::new(&Entity<AppState>, window, cx)` and is wired
  into the shell; keep that constructor signature and the view id `view-tooling` on the root element. Do not touch `views/mod.rs`, `state.rs`, `model.rs`, `theme.rs`, samples.
- Colours and sizes only from `cx.theme()` roles, `app.live()`/`radius_sm()` from `app/src/theme.rs` (trait `AppThemeExt`) and rem helpers; no hex, rgb, hsla or `px(` literals.
- Read-only product: no control may write. Omit Verify, Save, Replace key, Assign, Apply and similar; do not fake them.
- Selection is a domain id (`Option<SharedString>`), never a row index. Stable domain-derived ElementIds. No state mutation in `render`.
- Empty and offline states: keep last data, show text for missing values as an em dash. Text never colour alone. Sentence case copy.
- Test file `app/tests/tooling.rs` (`#[gpui_kit::test]`) copies the include pattern of `app/tests/plans.rs` (`#[path]` includes of sample, state, model, theme as needed).
- Do not delete, weaken or `#[ignore]` tests. No new dependencies.

## How to verify
```bash
cargo test -p app --test tooling
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/tooling.rs app/src/views/settings.rs
```
(the grep must find nothing.) Final note: say anything ambiguous you decided.

Files: app/src/views/tooling.rs, app/src/views/settings.rs, app/tests/tooling.rs, app/tests/settings.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (a whole screen).

## Goal
Two stubs in one task (both small). Replace `ToolingView` and `SettingsView` (keep constructors and view ids `view-tooling`, `view-settings`).
**Tooling** (design "Tooling"): title "Tooling" and subtitle. Section "Project tools": `DataTable` of `state.project_tooling()`: Project, RTK.md, Codex hook, Exploration policy, jCodeMunch; each cell text Installed / Missing / Outdated with tone (Installed success, Missing danger, Outdated warning). Section "TokenEconomizer by agent": a grid of `state.agent_tooling()`: agent name and Registered / Not registered. Counts in section headers ("Missing on n projects").
**Settings -> Orchestrators** (design "Settings: orchestrators"): left a settings section list (General, Appearance, Orchestrators, Hermes JEV and reviewer, Dispatch policy, Connection, Notifications; only Orchestrators is selectable, the rest are disabled with the text "Not in this version"). Right, Orchestrators: "Profiles" table (profile id with "default" mark, runtime, model, role check, projects); "Which profile leads" numbered ordered rules from `state.orchestrator_rules()` rendered as sentences ("Project is sapa-bnn -> codex-lead"); a **Try it** box: two `Select`s (project from `state.projects()`, task type from a fixed list ui, docs, tests, core, api, perf, tail, migration, research, review) and a difficulty `Select` (moderate, difficult); the result line shows the matching rule number and the profile that would lead using `model::rule_matches` (pure; do not duplicate its logic) and highlights that rule row. Nothing is saved; no save bar.

## Acceptance criteria
- [ ] Tooling tests: 9 project rows; Outdated/Missing cells have the right text; 17 agent entries with 4 "Not registered".
- [ ] Settings tests: 4 profiles with one default; 4 rules in order; Try it with project sapa-bnn highlights rule 1 and names codex-lead; task type ui highlights rule 2; docs + moderate highlights rule 3; non-Orchestrators sections are disabled.
