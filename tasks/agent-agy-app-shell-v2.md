# Task: S0 — Shell: five destinations, status bar from AppState, Ctrl+1..5

Plan: `oa2m-phase1` revision 2. Read first: `docs/spec/ui-design.md` (§2 shell, §4 states, §5 keys, §6 lexicon, §7 D-04/D-05/D-07),
`docs/spec/app-state-interface.md` (contract; do not edit), `app/src/state.rs` (merged AppState).
Files: app/src/views/mod.rs, app/src/views/assessments.rs, app/src/views/coordination.rs, app/src/main.rs, app/tests/shell.rs
Capabilities: gpui-kit UI, Rust. Impact: moderate (every view hangs off the shell).

## Goal
Restructure the `Shell` so it owns an `Entity<AppState>` and five destinations: Runs, Fleet, Plans, Assessments, Coordination.
The status bar shows the real connection status and counts from `AppState`. Later tasks replace the view bodies, one file each.

## Context
- Pattern: current `app/src/views/mod.rs` (Sidebar, `NavigationItem` workaround for stable ids, StatusBar).
- Nav ids: `nav-runs`, `nav-fleet`, `nav-plans`, `nav-assessments`, `nav-coordination`; view root ids `view-runs`, `view-fleet`,
  `view-plans`, `view-assessments`, `view-coordination`. The existing Live view root id `view-live` becomes `view-runs`
  (change it in `views/live.rs` ONLY that one string is out of scope: instead keep live.rs untouched and wrap it in a
  `div().id("view-runs")` inside the shell).
- Existing `live`, `fleet`, `plans` views keep their current constructors and sample data this task; do not edit them.
- `Shell::new(state: Entity<AppState>, window, cx)`. `main.rs` creates the entity with `cx.new(AppState::sample)`.
- New stub views `AssessmentsView` and `CoordinationView`: `new(state: &Entity<AppState>, window, cx)`, render a plain
  `Empty`-style placeholder text ("No assessments yet" / "No coordination events yet") for an empty list and otherwise a
  `v_flex` listing `id · state` rows; real UI comes later. Subscribe to `StateEvent::Changed` and `cx.notify()`.
- Status bar left: icon + text from `ConnectionStatus` (`Connecting`, `Live`, `Reconnecting (attempt N)`, `Polling`, `Offline`,
  `Couldn't connect. Check the address and token.` for `AuthFailed`, `Out of date` for `Stale`) — never colour alone;
  keep `role(Role::Status)` and `aria_label`. Add `updated N s ago` only if `last_sync_at` is Some (omit otherwise).
  Right: `{n} runs` plus muted `seq {seq}`; use `n == 1` singular.
- Remove sidebar header `Workspace` (D-04) and the "task(s)" copy (D-05). Make the sidebar collapsible (D-07).
- Keyboard: register actions for `Ctrl+1`..`Ctrl+5` (use `Cmd` on macOS) via `actions!`/`bind_keys` and `on_action`;
  see https://gpui-kit.com/docs/coding-guides.md (Events, actions, and focus). Component API: check
  https://gpui-kit.com/component/sidebar.md and /status-bar.md before using any method; never invent an API.
- Design rules (https://gpui-kit.com/docs/design-guides.md): tokens from `cx.theme()` only (no hex/rgb), spacing from the
  theme scale, `Button` only for commands, sentence case, no terminal period on labels.

## Scope
- In scope: the files listed above; update `app/tests/shell.rs` (`sidebar_switches_views` now covers five nav ids; add a
  keyboard test that Ctrl+3 selects Plans and a test that the status bar text equals `Offline` for the sample state).
- Out of scope — do NOT touch: `app/src/views/{live,fleet,plans}.rs`, `app/src/state.rs`, `docs/**`, `crates/**`, `.github/**`.

## Acceptance criteria
- [ ] Five nav items with the ids above, in the order Runs, Fleet, Plans, Assessments, Coordination; clicking selects and shows the view.
- [ ] `Ctrl+1..5` switch destinations (UI integration test with `#[gpui_kit::test]`).
- [ ] Status bar shows `Offline` for `AppState::sample`, and `{n} runs` with the right count; no `task(s)`, no `Workspace`.
- [ ] No raw colours or literal pixel sizes introduced except the existing sidebar width token if no theme equivalent exists (say which).
- [ ] `cargo test -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Don't change `AppState` or the contract. Match existing style; no unrelated refactors.
- If ambiguous, choose the simplest option and say so in a note at the end.
