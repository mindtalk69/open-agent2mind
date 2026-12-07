# Task: D14a - Providers, Assessments, Coordination polish (Windows visual review part 3)

Plan: `oa2m-design` rev 1 (W7). Source: operator screenshots on Windows (2026-12-07/08) compared with `.orca/drops/agent2mind desktop client — design spec.md`. Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; no network. Runs in parallel with D14b (`app/src/views/{mod,fleet,projects}.rs` are NOT yours).

Files: app/src/views/providers.rs, app/src/views/assessments.rs, app/src/views/coordination.rs, app/tests/providers.rs, app/tests/assessments.rs, app/tests/coordination.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

## Changes (exactly these)
Offline line pattern (copy from `projects.rs` after D13, or `dashboard.rs`): when `state.status() == ConnectionStatus::Offline`, a muted `text_sm` child "Offline · Showing last available data" with the same `test_text`, `px_4`, above the content.
1. `providers.rs`:
   - Add the page header the design has: title "Providers" (page-title style as `fleet.rs`/`projects.rs` headers use) and subtitle "Keys stay in this account's vault. The app sees a mask and a fingerprint." (muted `text_sm`), above the Providers / Routing matrix tabs, plus the offline line under the subtitle.
   - In the detail field grid (Endpoint, Credential, Fingerprint, Last checked) render "Not available offline" instead of a bare dash when the value is empty AND the status is Offline; when online and empty keep the existing dash. Use one dash glyph ("—") everywhere in the grid (Fingerprint currently looks shorter).
   - The Models table must not clip its last visible row: make it use the available height of the detail pane (`flex_1().min_h_0()`), not a fixed height, so the scroll area ends on a whole row.
   - Check what a selected provider with a rejected key (openai in the samples) renders. The design shows a red `Alert` in the detail pane explaining what to do ("The key failed validation. No agent bound to this provider can use its models. Replace the key in the web dashboard."). If missing, add it (gpui-kit `Alert`, danger variant, no button: writes are out of Phase 1); if present, leave it.
2. `assessments.rs`:
   - Offline line above the split. No page title (this screen is not in the design; D2 dropped in-view titles).
   - State chips: the `Tag` in the State column renders tiny with a wide empty box. Render it at the table's text size (`.small()` or the `Tag` size the Fleet Status column uses) and let it size to its text.
   - Detail pane: remove the redundant ID / State / Project / Revision field grid (they are already in the heading and the table row); keep the heading with its state tag.
   - Stages: look at the stage data type (`a2m-api`/`state.rs`). If a stage carries a status, outcome or time, show it next to the stage name (state tag + muted text); if it carries only a name, keep the names and report that in your final note. Do not invent data.
   - Align the Revision column right, as `plans.rs` does.
3. `coordination.rs`:
   - Offline line at the top, and a heading "Coordination" is NOT added.
   - Timestamps: replace the raw ISO string (`2026-12-06T10:00:00Z`) with a short UTC form "Dec 6 · 10:00 UTC". Add a private `fn format_notice_time(iso: &str) -> String` in this file (parse the `YYYY-MM-DDTHH:MM` fields by hand, month names from a const array, no new dependency); on any unparseable input return the original string. Keep the full ISO string in the accessibility label. Unit-test it (good input, other month, malformed input).
   - Give each notice a row structure: hairline separator (`cx.theme().border`) between entries and `py_3`, time on the left in a muted fixed-width column, summary on the right. Entries stay in newest-first order.
   - If an entry's `summary` or the data carries a source (Hermes, Orchestrator, JEV) as a separate field show it as a small muted `Tag`; if it does not, do not parse the text for it.

## Rules
- Edit only the listed files. No behaviour changes beyond the items. No new dependencies. Do not delete or ignore any test.
- Tokens only (`cx.theme()`, rems): no raw hex or px (the token audit in `app/tests/design.rs` must stay green). Keep the existing test-only `theme` include pattern where a file already has it.
- Stable domain-derived ElementIds; no state mutation in `render`.
- Tests: one assertion per view for the offline line; Providers header text and "Not available offline"; Assessments detail no longer repeats the ID grid and the Revision column is right-aligned (if a helper exists; otherwise skip that assertion and say so); Coordination `format_notice_time` unit tests and the formatted time visible in the rendered row. Use the helpers already in those test files.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
