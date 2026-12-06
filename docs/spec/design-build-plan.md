# Design build plan (plan `oa2m-design`, revision 1)

Source: [PRD r2](PRD.md) R18-R25 and [desktop design](desktop-design-2026-12-06.md). Read-only; no write controls (R8).
Decided 2026-12-06: Work views stay in a second sidebar group; theme and shell go first.

| id | Objective | Files | Lane | Depends | Verify |
|---|---|---|---|---|---|
| D1 | Theme tokens in gpui-kit (R19) | `app/src/theme.rs`, `app/src/main.rs`, `app/tests/theme.rs` | codex | - | `cargo test -p app` |
| D2 | Window shell: title bar, new sidebar (main group, Work group, coordinators, connection card), status bar, placeholders for new screens (R18) | `app/src/views/mod.rs`, `app/src/views/placeholder.rs`, `app/tests/shell.rs`, `app/tests/views.rs` | agy | - (disjoint files from D1) | `cargo test -p app` |
| D3 | Contract amendment: `AppState` gains providers, projects, tooling, orchestrator profiles, notices; samples | me (interface doc first), then codex: `app/src/state.rs`, `app/samples/**`, `crates/a2m-api/**` | orchestrator, codex | D2 | `cargo test --workspace` |
| D4 | Dashboard: summary strip, Needs attention, Recent dispatches, Timeline (R20) | `app/src/views/dashboard.rs` | agy | D2, D3 | `cargo test -p app dashboard` |
| D5 | Fleet list + detail rebuild (R21) | `app/src/views/fleet.rs` | agy | D2, D3 | `cargo test -p app fleet` |
| D6 | Providers (R21) | `app/src/views/providers.rs` | opencode | D2, D3 | `cargo test -p app providers` |
| D7 | Projects (R21) | `app/src/views/projects.rs` | codex | D2, D3 | `cargo test -p app projects` |
| D8 | Tooling + Settings/Orchestrators with Try it (R22) | `app/src/views/tooling.rs`, `app/src/views/settings.rs` | opencode / pi | D2, D3 | `cargo test -p app tooling settings` |
| D9 | Cross-view tests for the new shell | `app/tests/design.rs` | pi | D4-D8 | `cargo test -p app --test design` |
| D10 | Independent review | `docs/reviews/` | codebuddy (copilot once allowed) | D9 | report |
| 1b | Architecture graph, Dashboard Map (R23) | later | - | D10 | - |

Waves: W1 D1 || D2. W2 D3. W3 D4..D8 in parallel (one file each). W4 D9. W5 D10.
