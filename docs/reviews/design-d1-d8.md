# Design Implementation Review (D1–D8)

Reviewed range: `git diff b71ff5dd861148bd996aa9da1159309802cd9708..HEAD -- app/`
Criteria: `docs/spec/desktop-design-2026-12-06.md`, `docs/spec/PRD.md` (R18–R22), `docs/spec/app-state-interface.md` (Amendment A1), `tasks/agent-design-*.md`, and the `gpui-kit` Coding & Design Guides.

## Checks performed

- Inspected `app/src/theme.rs`, `app/src/main.rs`, `app/src/model.rs`, `app/src/sample.rs`, `app/src/state.rs`, `app/src/views/mod.rs`, `app/src/views/placeholder.rs`, `app/src/views/dashboard.rs`, `app/src/views/fleet.rs`, `app/src/views/providers.rs`, `app/src/views/projects.rs`, `app/src/views/tooling.rs`, `app/src/views/settings.rs`, and `app/tests/*.rs`.
- Ran `grep -rnE "rgb\(|rgba\(|hsla\(|px\(|0x[0-9a-fA-F]{6}|#[0-9a-fA-F]{6}" app/src/ --exclude=theme.rs`: only `app/src/views/mod.rs:77` and `app/src/views/mod.rs:80` (`WindowOptions` initial and minimum window bounds `1280x800` / `800x600`) use `px(`.
- Ran `cargo test -p app` (with `CARGO_TARGET_DIR=/tmp/oa2m-d10-target` because `/home` had < 1 GB free and initial linking hit `SIGBUS`):
  - `unittests src/main.rs`: `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s`
  - `tests/assessments.rs`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s`
  - `tests/coordination.rs`: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s`
  - `tests/dashboard.rs`: `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s`
  - `tests/fleet.rs`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s`
  - `tests/model.rs`: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
  - `tests/plans.rs`: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s`
  - `tests/projects.rs`: `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s`
  - `tests/providers.rs`: `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s`
  - `tests/runs.rs`: `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s`
  - `tests/settings.rs`: `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s`
  - `tests/shell.rs`: `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.48s`
  - `tests/state.rs`: `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s`
  - `tests/theme.rs`: `test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s`
  - `tests/tooling.rs`: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s`
  - `tests/views.rs`: `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s`
- Ran `CARGO_TARGET_DIR=/tmp/oa2m-d10-target cargo clippy --workspace --all-targets -- -D warnings`: `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 1m 05s` (exit 0).
- Ran `cargo fmt --check`: exited with code 0.

## Blocking findings

None.

## Non-blocking suggestions

1. **Test-only nested `theme` includes and `#[path]` duplication**
   - `app/src/views/dashboard.rs:21-30`, `app/src/views/dashboard.rs:158-161`, `app/src/views/providers.rs:25-35` (and `app/src/state.rs:16-18`, `app/tests/*.rs`)
   - What is wrong: `dashboard.rs` and `providers.rs` declare `#[cfg(test)] #[path = "../theme.rs"] #[allow(clippy::duplicate_mod)] mod theme;` because `app` is a binary-only crate (`app/Cargo.toml` has no `src/lib.rs`), forcing every integration test file in `app/tests/` to compile a separate copy of `src/` modules via `#[path = "../src/..."]`.
   - Rule: `gpui-kit` Coding Guides ("Architecture at a glance" / crate boundaries) and maintainability (avoids `duplicate_mod` suppressions and recompiling the app per test binary).
   - Concrete fix: Add `app/src/lib.rs` exporting `pub mod model; pub mod sample; pub mod state; pub mod theme; pub mod views;`, call into `app` from `app/src/main.rs`, replace `#[cfg(test)] mod theme` in `dashboard.rs` / `providers.rs` with `use crate::theme::AppThemeExt;`, and update `app/tests/*.rs` to import from `app::*` instead of using `#[path]`.

2. **Chip corner radius token not used in Projects**
   - `app/src/views/projects.rs:145`, `app/src/views/projects.rs:419`
   - What is wrong: The orchestrator chip uses `.rounded_sm()` instead of the product chip token `cx.radius_sm()` (`5 px`, defined in `app/src/theme.rs:17-28` specifically because gpui-kit's native `sm` is `3.5 px`).
   - Rule: `docs/spec/desktop-design-2026-12-06.md` ("Theme tokens": `Radius: sm 5 (chips)`), `gpui-kit` Design Guides ("Tokens before values").
   - Concrete fix: Import `crate::theme::AppThemeExt` in `app/src/views/projects.rs` (after adding `lib.rs` or matching the `theme` import) and replace `.rounded_sm()` with `.rounded(cx.radius_sm())`.

3. **Missing `aria_label` on Providers model filter input**
   - `app/src/views/providers.rs:533`
   - What is wrong: `Input::new(&self.model_filter).small()` relies only on placeholder text `"Filter models"` and has no `.aria_label("Filter models")` (unlike `app/src/views/fleet.rs:576`).
   - Rule: `gpui-kit` Design Guides ("Accessibility checklist": "controls have accessible names").
   - Concrete fix: Add `.aria_label("Filter models")` to `Input::new(&self.model_filter)`.

4. **Document presence marks in Projects table rely on colour/luminance when present**
   - `app/src/views/projects.rs:168-188`
   - What is wrong: Each `S I L G` mark in the Documents cell distinguishes `Present` (`theme.foreground`) from `Missing` (`theme.muted_foreground`) visually by text colour alone when no row is selected, and sets `aria_label` only on missing marks (`projects.rs:183-185`).
   - Rule: `gpui-kit` Design Guides ("Accessibility checklist": "status is not communicated by color alone"; "controls have accessible names"). (Note: `tasks/agent-design-projects.md` explicitly requested this exact `S I L G` foreground/muted layout.)
   - Concrete fix: Set `.aria_label(format!("{name} present"))` on present marks as well, and consider a non-colour visual cue (such as a dimmed/strikethrough or `·` vs letter) for missing documents in the table cell.

5. **Inconsistent inline Offline/Stale banners across views**
   - `app/src/views/providers.rs:580-693`, `app/src/views/projects.rs:304-467` (and `Stale` across `dashboard.rs`, `fleet.rs`, `tooling.rs`, `settings.rs`)
   - What is wrong: `dashboard.rs`, `fleet.rs`, `tooling.rs`, and `settings.rs` render an inline `"Offline · Showing last ..."` banner when `ConnectionStatus::Offline`, whereas `providers.rs` and `projects.rs` do not; none of the views render an inline banner for `ConnectionStatus::Stale`, relying on `StatusBar` (`views/mod.rs:516-565`) to show `"Offline"` / `"Out of date"`.
   - Rule: `docs/spec/ui-design.md` §4 ("Offline or stale"), `gpui-kit` Design Guides ("Design review checklist" #5 consistency).
   - Concrete fix: Either rely consistently on `StatusBar` for connection state or extract a shared offline/stale banner helper used across all views.

6. **Minor copy punctuation in Fleet subtitle**
   - `app/src/views/fleet.rs:502`
   - What is wrong: Uses an ASCII hyphen (`"{} agents - coordinators are observed, never dispatched"`) instead of an em dash or middle dot (`—` / `·`) used elsewhere in the UI.
   - Rule: `gpui-kit` Design Guides ("Interface language").
   - Concrete fix: Replace `-` with `—` (or `·`).

7. **Intentional Phase 1 / Amendment A1 spec deferrals (PRD R18–R22)**
   - `app/src/views/mod.rs:170,262-287,321-324,424-445,516-565`, `app/src/views/dashboard.rs:251-365`, `app/src/views/providers.rs:614-641`, `app/src/views/settings.rs:251-264`
   - What is omitted relative to `docs/spec/desktop-design-2026-12-06.md` and `PRD.md` R18–R22:
     - Title bar server label (`SERVER_NAME`) is static rather than a picker, and the drift warning chip is omitted (no Apply/drift data yet).
     - Sidebar `Fleet`, `Providers`, `Projects` items omit item counts `(17)`, `(11)`, `(17)`; coordinator rows show `"No data"` (`CoordinationEntry` lacks a state field).
     - Status bar omits "when `strategy.json` was last saved" (no field in `AppState`).
     - Dashboard summary cards omit one-line notes; Timeline omits the "now" line and hover tooltips (uses dispatch list order without clocks).
     - Architecture screen, Dashboard Map tab, and Providers Routing matrix tab render `Empty` placeholders (Phase 1b / later version).
     - Settings sections other than `Orchestrators` are disabled (`"Not in this version"`).
   - Rule: `docs/spec/PRD.md` R18–R22, `docs/spec/desktop-design-2026-12-06.md`.
   - Concrete fix: No immediate action required for Phase 1; wire these once the corresponding `AppState` / Phase 1b / Phase 3 backend routes land.

## Unverified areas

- Visual rendering on a real Windows desktop (native `Segoe UI Variable` font metrics, Windows title-bar chrome, and DPI scaling); tests ran headless on Linux with `gpui_kit::test`.
- Interactive mouse hover/focus-ring appearance and keyboard `Tab` traversal order through every nested table/list control beyond the scripted navigation and selection tests in `app/tests/`.
- `ConnectionStatus::Stale` and `ConnectionStatus::AuthFailed` behaviour inside the individual D4–D8 view tests (tested on `Shell` in `app/tests/shell.rs`, not per-view).
