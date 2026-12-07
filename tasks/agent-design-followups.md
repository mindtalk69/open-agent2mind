# Task: D11 - review follow-ups (small fixes)

Plan: `oa2m-design` rev 1 (W5). Source: `docs/reviews/design-d1-d8.md` (non-blocking items 2, 3, 4, 6). Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; no network.

Files: app/src/views/projects.rs, app/src/views/providers.rs, app/src/views/fleet.rs, app/tests/fleet.rs, app/tests/projects.rs, app/tests/providers.rs, app/tests/design.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

## Changes (exactly these)
1. `projects.rs`: replace both `.rounded_sm()` (orchestrator chip, about lines 145 and 419) with `.rounded(cx.radius_sm())`, using the same test-only `theme` include pattern already used in `dashboard.rs` (`#[cfg(not(test))] use crate::theme::AppThemeExt;` plus the `#[cfg(test)] #[path = "../theme.rs"] #[allow(dead_code, clippy::duplicate_mod, reason = "...")] mod theme; #[cfg(test)] use theme::AppThemeExt;` block, copied from `providers.rs`).
2. `providers.rs`: add `.aria_label("Filter models")` to the model filter `Input` (about line 533), as `fleet.rs` does for its filter.
3. `projects.rs`: add `.aria_label(format!("{name} present"))` to document marks that are present (missing marks already have "<name> missing"). Keep letters and colours as they are.
4. `fleet.rs`: in the subtitle replace the ASCII hyphen with an em dash: "17 agents — coordinators are observed, never dispatched". Update the one assertion in `app/tests/fleet.rs` (line ~108) to match.
5. `app/tests/design.rs`: the test `views_use_theme_tokens_only` is `#[ignore]`d because `views/mod.rs` `window_options` uses `px()` for window bounds (no theme token or rem exists before a window opens). Un-ignore it and make the scan skip the lines inside `pub fn window_options` in `views/mod.rs` only (skip from that fn signature to its closing brace); add a one-line comment saying why. Do not skip any other line.

## Rules
- Edit only the listed files. Do not change behaviour beyond the five items. No new dependencies. Do not delete or ignore any other test.
- Add one assertion each to `app/tests/projects.rs` (a present mark has aria label "<name> present") and `app/tests/providers.rs` (filter input is reachable by aria label "Filter models") using the existing helpers in those files.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
