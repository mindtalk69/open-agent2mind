# Task: D2 - Window shell from the operator's design

Plan: `oa2m-design` rev 1. Read first: `docs/spec/desktop-design-2026-12-06.md` (sections "Window shell"), `docs/spec/PRD.md` R18,
`docs/spec/app-state-interface.md`, `app/src/views/mod.rs` (the file you change). Use your installed `gpui-kit` and
`gpui-kit-design-guides` skills; `docs/reference/gpui-kit/` is the offline fallback. Do not fetch anything from the network.
Colours: only `cx.theme()` roles; no hex, rgb, hsla or px literals. Another task (D1) installs the theme at the same time in
`app/src/theme.rs` and `main.rs`; do not touch those files. Read-only product: no control may write.

Files: app/src/views/mod.rs, app/src/views/placeholder.rs, app/tests/shell.rs, app/tests/views.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (every screen sits in this frame).

## Goal
Replace the five-item sidebar with the design's shell. Existing views (Runs, Fleet, Plans, Assessments, Coordination) keep working
unchanged and keep their element ids.

## Specifics
1. `enum View`: Dashboard, Fleet, Providers, Projects, Tooling, Architecture, Runs, Plans, Assessments, Coordination, Settings.
2. Sidebar, in order. Main group: Dashboard, Fleet, Providers, Projects, Tooling, Architecture. Group labelled "Work": Runs, Plans,
   Assessments, Coordination. Bottom: Settings. Nav ids: `nav-dashboard`, `nav-fleet`, `nav-providers`, `nav-projects`, `nav-tooling`,
   `nav-architecture`, `nav-runs`, `nav-plans`, `nav-assessments`, `nav-coordination`, `nav-settings`. Selected item = filled
   background (the Sidebar component's active state), no coloured edge bar. Keep the collapse toggle.
3. Between nav and Settings: a "Coordinators" list (Claude, Hermes, JEV) with a state word on the right, ids `coordinator-claude`,
   `coordinator-hermes`, `coordinator-jev`. Read `AppState::coordination()` and show the latest entry's state if the entry has one;
   otherwise show "No data". Do not invent states. Text, never colour alone.
4. Below Settings: a connection card, id `connection-card`: server name (a constant label "mlk-server" for now, comment that it
   comes from config later), and `connection_label(status)` text. Keep the existing `connection-status` element in the status bar.
5. Title bar: app name "agent2mind", a server label "mlk-server", and a search field placeholder "Search agents, projects and commands"
   showing a `Kbd` "Ctrl K". The search field is disabled and has the tooltip "Not available in this version". No drift chip yet (no data).
6. Status bar: keep what exists; add right-side "v" + `env!("CARGO_PKG_VERSION")`. Keep `run-count` and `sequence`.
7. Shortcuts: Ctrl+1..9 select, in sidebar order, the first nine (Dashboard..Assessments); Ctrl+0 Coordination; Ctrl+, Settings
   (Cmd on macOS). Actions named `ShowDashboard`, `ShowProviders`, etc.
8. New views Dashboard, Providers, Projects, Tooling, Architecture, Settings render `placeholder::Placeholder` (new file): an `Empty`
   with the destination title and the text "Coming in the next step." and element id `view-<name>`. They must be replaced
   later by one file each, so keep construction in one match arm per view.
9. Default selected view on start: Dashboard.
10. Update `app/tests/shell.rs` and `app/tests/views.rs` for the new ids, order and shortcuts (they currently assume five items and
    Ctrl+1..5 = Runs..Coordination, and start on Runs). Keep every existing assertion's intent; do not delete or `#[ignore]` tests.

## Acceptance criteria
- [ ] `cargo test -p app` passes entirely, including updated shell and views tests, plus new tests: all 11 nav ids exist and each
      switches to its view id; "Work" group label present; keyboard shortcuts Ctrl+1, Ctrl+7, Ctrl+0, Ctrl+, reach the right view;
      coordinators show "No data" when state has none; search field is disabled.
- [ ] `grep -nE "rgb\(|hsla\(|0x[0-9A-Fa-f]{6}|px\(" app/src/views/mod.rs app/src/views/placeholder.rs` finds only the existing
      `window_options` px (size and min size).
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- Do not edit `state.rs`, other views, `main.rs`, `theme.rs`, crates, docs, workflows.
- Stable ElementIds from domain names; no state mutation in `render`; Button only for commands.
- If something is ambiguous choose the simplest option and note it at the end.
