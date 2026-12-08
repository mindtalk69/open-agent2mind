# Task: D15b - Plans title and clipped columns

Plan: docs/spec/design-build-plan.md "UI/UX follow-up". Design: docs/spec/desktop-design-2026-12-06.md.
Use the installed `gpui-kit` and `gpui-kit-design-guides` skills; no network.

Files: app/src/views/plans.rs, app/src/views/fleet.rs, app/tests/plans.rs, app/tests/fleet.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

Seen on Windows with a 1283x801 window and the sidebar expanded.
1. `plans.rs`: add the page title "Plans", with the same header block (title, then the offline line) as the "Runs" header in `app/src/views/live.rs`. The title shows online too.
2. `plans.rs`: in the side-by-side layout the plans list cuts off the Project column. Size the list panel so Id, State and Project are fully visible at 1283x801, while the detail tasks table still shows Attempt there. Keep the stacked layout below `NARROW_WINDOW_WIDTH` and its tests; the title must not push stacked content off an 800x600 window.
3. `fleet.rs`: the "Merged - 7 d" header is cut off by the detail pane. Fit the six columns (adjust rem widths and/or split sizes) so that header is fully visible at 1283x801, without truncating the longest model name in the fixtures and keeping the detail pane usable.

## Rules
Only the listed files. No new dependencies. Theme tokens and rems only (`app/tests/design.rs` stays green). Do not delete, skip or weaken tests.
Add geometry tests with `simulate_window_resize` at 1283x801 for items 2 and 3, and an assertion for item 1.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
