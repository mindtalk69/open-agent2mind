# Task: D14b - Sidebar, title bar, Fleet list width, Projects document chips (Windows visual review part 3)

Plan: `oa2m-design` rev 1 (W7). Source: operator screenshots on Windows compared with `.orca/drops/agent2mind desktop client — design spec.md` (Window shell, Fleet, Projects sections; theme tokens) and `.orca/drops/agent2mind desktop redesign.pdf` pages 1-5. Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; no network. Runs in parallel with D14a (`providers.rs`, `assessments.rs`, `coordination.rs` are NOT yours).

Files: app/src/views/mod.rs, app/src/views/fleet.rs, app/src/views/projects.rs, app/tests/shell.rs, app/tests/fleet.rs, app/tests/projects.rs
Capabilities: gpui-kit UI, Rust. Impact: routine.

## Changes (exactly these)
1. `mod.rs` sidebar: (a) width 14.5 rem (design 232 px; currently about 11.5 rem), set via the Sidebar width API, no px. (b) Counts beside Fleet, Providers and Projects (design: "Fleet 17", "Providers 11", "Projects 17"): right-aligned muted `text_sm` number from `state.fleet().len()`, `state.providers().len()`, `state.projects().len()`. Check `gpui-kit.com/component/sidebar.md` for a suffix/badge API on `SidebarMenuItem`; if there is none, skip the counts and say so in your final note (do not hack layout). Nav item ElementIds stay unchanged.
2. `mod.rs` title bar: (a) height 2.5 rem (design 40 px; currently about 34 px) if the title bar height is settable via `TitleBar`/shell styling; if it is fixed by the component, leave it and say so. (b) Drift chip at the right of the search box, before the window controls: a warning-tinted `Tag`/`Button` (ghost) "Drift on N agents" shown only when N > 0, where N = agents whose status is drift. Reuse the way `fleet.rs` derives its Drift tab count (move a small pub(crate) helper if needed, inside these files only). Clicking it selects `View::Fleet` (no write action; the Apply sheet is out of Phase 1). Stable id `title-drift`.
3. `fleet.rs`: the list panel is too narrow, so the Provider and Merged - 7 d columns (declared 9 + 8 rem) are clipped off the right edge. Widen the list panel's default size to fit all six columns (`resizable_panel().size(...)` in rems; keep a `size_range` so it stays resizable) and let the detail panel take the rest. Keep detail behaviour from D12 untouched.
4. `projects.rs` Documents column: render each of S I L G as a chip like the design (PDF page 5): present = success-tinted fill and border with the letter in `cx.theme().success`; missing = dim (`muted` fill, `muted_foreground` letter, no border). Use `cx.theme()` tokens only; `radius_sm`. Keep the existing aria labels ("<name> present" / "<name> missing") and ids. The In Apply column: show the design's switch look only as read-only text with colour: "Yes" in `success`, "No" in `muted_foreground` (no interactive switch in Phase 1).

## Rules
- Edit only the listed files. No behaviour changes beyond the items. No new dependencies. Do not delete or ignore any test.
- Tokens only (`cx.theme()`, rems): no raw hex or px, except the window options already exempted in the audit. The token audit in `app/tests/design.rs` must stay green. Keep the existing test-only `theme` include pattern where a file already has it.
- Stable domain-derived ElementIds; no state mutation in `render`.
- Tests: sidebar counts visible (or a note that the API has none); drift chip visible with the sample drift count and clicking it shows `view-fleet`; Fleet list shows the Provider and Merged column headers; Projects present/missing chips have distinct aria labels (existing) and the In Apply text. `app/tests/theme.rs`/`shell.rs` rem-base test must still pass.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
