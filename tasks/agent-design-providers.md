# Task: D6 - Providers

Plan: `oa2m-design` rev 1 (W3). Read first: `docs/spec/desktop-design-2026-12-06.md` (your screen's section, and its screenshot description),
`docs/spec/PRD.md` R21, `docs/spec/app-state-interface.md` **Amendment A1** (the selectors you read; do not change them), and the existing
pattern to copy: `app/src/views/plans.rs` (master-detail, selection by domain id, `StateEvent::Changed`) with its test `app/tests/plans.rs`.
Use your installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch from the network.

## Rules (all tasks)
- Edit only the files in `Files:`. Your view is a stub today: `app/src/views/providers.rs` already exists with `ProvidersView::new(&Entity<AppState>, window, cx)` and is wired
  into the shell; keep that constructor signature and the view id `view-providers` on the root element. Do not touch `views/mod.rs`, `state.rs`, `model.rs`, `theme.rs`, samples.
- Colours and sizes only from `cx.theme()` roles, `app.live()`/`radius_sm()` from `app/src/theme.rs` (trait `AppThemeExt`) and rem helpers; no hex, rgb, hsla or `px(` literals.
- Read-only product: no control may write. Omit Verify, Save, Replace key, Assign, Apply and similar; do not fake them.
- Selection is a domain id (`Option<SharedString>`), never a row index. Stable domain-derived ElementIds. No state mutation in `render`.
- Empty and offline states: keep last data, show text for missing values as an em dash. Text never colour alone. Sentence case copy.
- Test file `app/tests/providers.rs` (`#[gpui_kit::test]`) copies the include pattern of `app/tests/plans.rs` (`#[path]` includes of sample, state, model, theme as needed).
- Do not delete, weaken or `#[ignore]` tests. No new dependencies.

## How to verify
```bash
cargo test -p app --test providers
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/providers.rs
```
(the grep must find nothing.) Final note: say anything ambiguous you decided.

Files: app/src/views/providers.rs, app/tests/providers.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (a whole screen).

## Goal
Providers screen (design "Fleet, Providers and Projects"), master-detail:
- Left list (`providers-list`, gpui-kit `List` or `DataTable`): provider label with id beneath, a key-state dot with text (Accepted success, Rejected danger, Unknown muted), and the model count on the right. Selection by provider id; first selected by default.
- Right detail (`provider-detail`): title (label), subtitle id; a key-state badge; a description list: Endpoint, Credential (masked), Fingerprint (monospace), Last checked, each em dash when absent; a Rejected key shows an `Alert` (danger) "The key was rejected. Replace it in the web dashboard." (text only, no action); a "Models" table (Model monospace, Used by: `used_by` or "Unbound") with a filter input; a "Bound agents" list (agent, role) with the note "A binding is a policy. It does not prove the agent's last run used this provider."
- Header tabs `Providers` / `Routing matrix`; the matrix tab shows `Empty` "Routing matrix comes in a later version".

## Acceptance criteria
- [ ] Tests: 11 providers listed; selecting `openai` shows the rejected-key alert and not the models of azure-openai; selecting `azure-openai` shows 12 models; model filter narrows; bound agents shown; Routing matrix tab shows the later-version text; selection survives a state change.
