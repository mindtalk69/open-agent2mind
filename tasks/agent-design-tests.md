# Task: D9 - design token audit and screen render tests

Plan: `oa2m-design` rev 1 (W4). Read `docs/spec/desktop-design-2026-12-06.md` (token rules), PRD R19, and the existing pattern `app/tests/views.rs`
(`open_shell`, `all_eleven_destinations_are_reachable`). Use your installed `gpui-kit` skill; do not fetch from the network.

Files: app/tests/design.rs
Capabilities: Rust tests, gpui-kit headless tests. Impact: routine (tests only).

## Goal
Create `app/tests/design.rs` with exactly these tests (copy the `#[path]` includes and `open_shell` helper from `app/tests/views.rs`):
1. `views_use_theme_tokens_only`: read every `app/src/views/*.rs` with `include_str!`-style compile-time inclusion or `std::fs` relative to `env!("CARGO_MANIFEST_DIR")`; fail with the file and line if any non-comment line contains `rgb(`, `hsla(`, `rgba(`, `0x` followed by 6 hex digits, or `px(`. Lines inside `#[cfg(test)]` modules and `//` comments are ignored.
2. `new_screens_render_their_ids_with_sample_data`: open the shell, click each of `nav-dashboard`, `nav-fleet`, `nav-providers`, `nav-projects`, `nav-tooling`, `nav-settings` and assert the matching `view-<name>` id is visible.
3. `placeholder_is_gone_for_designed_screens`: for the same six screens assert the text "Coming in the next step." is NOT present (use the TestQuery text helper used in `app/tests/views.rs` or `window.find`; copy the existing pattern).

## Rules
- Edit only `app/tests/design.rs`. Do not change any `src/` file; if a test reveals a real defect, leave the test failing is NOT allowed: report it in the final note and mark that single test `#[ignore = "defect: <short reason>"]`.
- No new dependencies. Do not delete, weaken or ignore existing tests.

## How to verify
```bash
cargo test -p app --test design
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
