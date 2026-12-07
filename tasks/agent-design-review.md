# Task: D10 - independent review of the design implementation (D1-D8)

Plan: `oa2m-design` rev 1 (W4). You are an independent reviewer: do not edit any source or test file.

Files: docs/reviews/design-d1-d8.md
Capabilities: code review (Rust, gpui-kit). Impact: moderate.

## Inputs
- Reviewed range: `git diff b71ff5dd861148bd996aa9da1159309802cd9708..HEAD -- app/` (D1 theme, D2 shell, D3 state/samples, D4 Dashboard, D5 Fleet, D6 Providers, D7 Projects, D8 Tooling and Settings).
- Original criteria: `docs/spec/desktop-design-2026-12-06.md`, `docs/spec/PRD.md` R18-R22, `docs/spec/app-state-interface.md` Amendment A1, and the task briefs `tasks/agent-design-*.md`.
- Test results: run `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and quote the summary lines.
- Use the installed `gpui-kit` and `gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. No network.

## Deliverable
Write `docs/reviews/design-d1-d8.md` with sections: Checks performed; Blocking findings; Non-blocking suggestions; Unverified areas.
Each finding: file:line, what is wrong, the rule it breaks (spec section, gpui-kit coding or design guide item), concrete fix. Check at least:
1. Token discipline: raw colours or px outside `app/src/theme.rs`; tokens match the spec table.
2. Stable identity: ElementIds and selection by domain id, never row index; nothing mutated in `render`.
3. Read-only: no control that writes or suggests writing; copy matches the lexicon and uses em dash for missing values.
4. State coverage: empty, offline and stale handled per screen; status never conveyed by colour alone.
5. Accessibility: aria labels on icon-only or glyph-only marks, keyboard path.
6. Duplication or hacks: the test-only nested `theme` includes in `dashboard.rs` and `providers.rs`; say whether a single clean fix exists.
7. Spec gaps: anything in R18-R22 not implemented or not covered by a test.
Do not pad: if there is nothing to report in a section write "None". Distinguish blocking from non-blocking.

## How to verify
`test -s docs/reviews/design-d1-d8.md` and `git diff --name-only` shows only that file.
