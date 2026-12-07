# Task: D13 - Windows visual review polish, part 2 (Runs, Plans, Projects, Architecture)

Plan: `oa2m-design` rev 1 (W6). Source: operator screenshots on Windows (2026-12-07). Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; no network. Runs in parallel with D12 (`app/src/views/{mod,fleet,dashboard,tooling,settings}.rs` are NOT yours).

Files: app/src/views/placeholder.rs, app/src/views/live.rs, app/src/views/plans.rs, app/src/views/projects.rs, app/samples/plans.json, app/tests/runs.rs, app/tests/plans.rs, app/tests/projects.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

## Changes (exactly these)
1. Offline line on Projects, Runs and Plans. Dashboard shows, when `state.status() == ConnectionStatus::Offline`, a muted `text_sm` line "Offline · Showing last available data" under its header (`dashboard.rs` ~line 480, copy that pattern; do not edit `dashboard.rs`). Add the same line (same text, same `test_text`) at the top of `projects.rs`, `live.rs` (Runs, in the non-empty branch above the split) and `plans.rs` (above the split, both branches). Use `crate::state` `ConnectionStatus` as `dashboard.rs` imports it; keep the existing test-only `theme` include pattern where a file already has it.
2. `live.rs` Runs: the first table row is half hidden under the header when the last row is selected, and the log has no label. (a) Make the table scroll the selected row fully into view when it is selected or the rows change (use the `TableState` API that `fleet.rs`/`plans.rs` use, e.g. `scroll_to_row`, after checking `gpui-kit.com/component/data-table.md`), and keep the initial panel size large enough for the 4 sample rows plus header (raise `rems(12.)` to `rems(14.)` if needed). (b) Add a one-line header above the log list: "Log · <run label or id> · <n> lines" in muted `text_sm`, with `test_text`.
3. `plans.rs` detail pane: add a visible heading above the objective: the string already built for the aria label (`"<id> · <state_label> · revision <n>"`), `font_semibold`, with `test_text`.
4. `app/samples/plans.json`: give each sample plan a `counts` object so the Counts column is not empty, e.g. sample-client `{"ready": 1, "queued": 1}`, sample-delivery `{"running": 1, "accepted": 2}`, sample-foundation `{"accepted": 3}`. The model formats them as "accepted: 1, running: 2" (sorted keys); do not change the formatter. Check that no test in `app/tests` or `crates/` that reads this file breaks; update the expected strings in `app/tests/plans.rs` only.
5. `placeholder.rs` (Architecture): change the description from "Coming in the next step." to "The architecture view is planned for a later release." Keep the `Empty` component. Update any assertion that names the old text (the `design.rs` check only forbids it on the six designed screens, leave it).

## Rules
- Edit only the listed files. No behaviour changes beyond the five items. No new dependencies. Do not delete or ignore any test.
- Tokens only (`cx.theme()`, rems): no raw hex or px (the token audit in `app/tests/design.rs` must stay green).
- No follow/jump-to-latest indicator and no table-width changes in this task (deferred).
- Add: one test per view asserting the offline line is shown under the sample/offline state (Projects, Runs, Plans), one for the Runs log header, one for the Plans detail heading, using the helpers already in those test files.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
