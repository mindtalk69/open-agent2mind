# Task: D12 - Windows visual review polish (status age, offline wording, unconfigured agent detail)

Plan: `oa2m-design` rev 1 (W6). Source: operator screenshots of Dashboard and Fleet on Windows (2026-12-07). Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; no network.

Files: app/src/views/mod.rs, app/src/views/fleet.rs, app/src/views/dashboard.rs, app/src/views/tooling.rs, app/src/views/settings.rs, app/tests/fleet.rs, app/tests/dashboard.rs, app/tests/tooling.rs, app/tests/settings.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

## Changes (exactly these)
1. `views/mod.rs` status bar: the sync age renders `updated 102133 s ago`. Add a private `fn format_age(seconds: u64) -> String` next to `seconds_since_sync` and use it: `< 60` -> `"{n} s ago"`, `< 3600` -> `"{m} min ago"`, `< 86400` -> `"{h} h ago"`, otherwise `"{d} d ago"` (integer division). The label becomes `updated <age>`. Add unit tests in the existing `mod tests` block covering 0, 59, 60, 3599, 3600, 86399, 86400.
2. Offline wording: `fleet.rs` says "Offline · Showing last known fleet" while dashboard, settings and tooling say "Offline · Showing last available data". Make `fleet.rs` use "Offline · Showing last available data" (view and test). Do not add a shared helper (needs the `lib.rs` refactor, out of scope).
3. `fleet.rs` detail pane for an agent whose `model` is `unconfigured`:
   - Provider order: render "No provider configured" instead of the provider list (also keep the existing empty-list case, but with the same text instead of a bare dash).
   - "Command Hermes will run": when `agent.command` is `None`, render "Not configured" instead of a bare dash.
   - Extra flags keeps the existing em dash for none.

## Rules
- Edit only the listed files. No behaviour changes beyond the three items. No new dependencies. Do not delete or ignore any test.
- Tokens only (`cx.theme()`, rems): no raw hex or px (the token audit in `app/tests/design.rs` must stay green).
- Fleet pulse (dashboard) is intentionally slot-ordered with no clock claims: do NOT add a time axis.
- Tests: update the fleet offline assertion; add one fleet test that selects `freebuff` (model `unconfigured`) and asserts "No provider configured" and "Not configured" are present, using the helpers already in `app/tests/fleet.rs`.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
