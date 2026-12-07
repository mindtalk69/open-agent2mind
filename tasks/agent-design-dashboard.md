# Task: D4 - Dashboard

Plan: `oa2m-design` rev 1 (W3). Read first: `docs/spec/desktop-design-2026-12-06.md` (your screen's section, and its screenshot description),
`docs/spec/PRD.md` R20, `docs/spec/app-state-interface.md` **Amendment A1** (the selectors you read; do not change them), and the existing
pattern to copy: `app/src/views/plans.rs` (master-detail, selection by domain id, `StateEvent::Changed`) with its test `app/tests/plans.rs`.
Use your installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch from the network.

## Rules (all tasks)
- Edit only the files in `Files:`. Your view is a stub today: `app/src/views/dashboard.rs` already exists with `DashboardView::new(&Entity<AppState>, window, cx)` and is wired
  into the shell; keep that constructor signature and the view id `view-dashboard` on the root element. Do not touch `views/mod.rs`, `state.rs`, `model.rs`, `theme.rs`, samples.
- Colours and sizes only from `cx.theme()` roles, `app.live()`/`radius_sm()` from `app/src/theme.rs` (trait `AppThemeExt`) and rem helpers; no hex, rgb, hsla or `px(` literals.
- Read-only product: no control may write. Omit Verify, Save, Replace key, Assign, Apply and similar; do not fake them.
- Selection is a domain id (`Option<SharedString>`), never a row index. Stable domain-derived ElementIds. No state mutation in `render`.
- Empty and offline states: keep last data, show text for missing values as an em dash. Text never colour alone. Sentence case copy.
- Test file `app/tests/dashboard.rs` (`#[gpui_kit::test]`) copies the include pattern of `app/tests/plans.rs` (`#[path]` includes of sample, state, model, theme as needed).
- Do not delete, weaken or `#[ignore]` tests. No new dependencies.

## How to verify
```bash
cargo test -p app --test dashboard
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/dashboard.rs
```
(the grep must find nothing.) Final note: say anything ambiguous you decided.

Files: app/src/views/dashboard.rs, app/tests/dashboard.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (a whole screen).

## Goal
Build the Dashboard (design section "Dashboard", without the Map): top to bottom
1. **Summary strip** (`dashboard-summary`): five figures from `state.summary()`: Running, Queued, Merged today, Held at gate, Reassigned, each a number and a muted label. The Running figure uses `cx.live()` as text colour only when > 0 (the one allowed glow); Held uses `warning` when > 0.
2. **Fleet pulse** panel (`dashboard-pulse`): a Timeline | Map switch in its header (use the gpui-kit tab/segmented control; the Map tab is present but selecting it shows `Empty` "Map comes in a later version"). Timeline: one row per agent from `state.fleet()`, and for each agent the dispatches from `state.recent_dispatches()` as small bars labelled by result text; bar tone by `DispatchResult` (Merged success, Failed danger, Held warning, Review info, Queued muted/dashed style not required, Running `live`). Time axis is the order of the sample list (no real clock); do not invent timestamps. Row ids `timeline-<agent>`.
3. **Needs attention** (`dashboard-attention`): one card per `state.notices()`, title, body, severity marker with an icon plus text; an action label is shown as plain text (the action is not wired, no Button).
4. **Recent dispatches** (`dashboard-recent`): `DataTable` with Time, Agent, Lane, Work, Result (result as text + tone). Row ids from time+agent.
Page title "Dashboard" (20 equivalent via theme text size) and a one-line subtitle "<n> agents on <server_label>".

## Acceptance criteria
- [ ] Tests: summary shows 3, 2, 14, 1, 9 from the sample; five attention cards for the sample notices count (assert the count equals `state.notices().len()`); recent table has 5 rows; Timeline has a row per fleet agent; the Map tab shows the later-version text; view id present.
