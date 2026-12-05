# Phase-1 build plan (plan `oa2m-phase1`, revision 1, state: draft)

Implements [PRD §5](PRD.md#5-phase-1-requirements). Every task builds and tests on mlk-server (Linux). Briefs go
in `tasks/<branch>.md` from `tasks/TEMPLATE.md` once dispatch is authorized.

## Task DAG

```text
T0 workspace + API types (orchestrator foundation)
 ├── T1 http+SSE client crate ──┬── T4 Live runs view ──┐
 │                              │                        │
 ├── T2 read-model crate ───────┼── T5 Fleet view ───────┼── T8 review
 │                              └── T6 Plans/Assess/Coord┘
 ├── T3 CI: Linux tests + windows-latest compile
 └── T7 tests: SSE reconnect / bootId / replay (after T1)
```

| id | Objective | Files | Verify | Lane (fleet.json) | Depends on |
|---|---|---|---|---|---|
| T0 | Cargo workspace (`crates/a2m-api`, `crates/a2m-client`, `crates/a2m-model`, `app/`); serde types for every route in PRD R7 plus the live events in R6 | `Cargo.toml`, `crates/a2m-api/**` | `cargo check --workspace` | orchestrator: defines the shared interfaces | — |
| T1 | reqwest client with Bearer auth; SSE parser with `Last-Event-ID`, a `bootId` reset rule and a polling fallback | `crates/a2m-client/**` | `cargo test -p a2m-client` | core: `copilot` | T0 |
| T2 | Pure view models: apply snapshot and patch to state; Fleet, Plans, Assessments, Coordination selectors | `crates/a2m-model/**` | `cargo test -p a2m-model` | core: `omp` (or qwen once it has a lane) | T0 |
| T3 | CI workflow: Linux `cargo test` with lavapipe; `windows-latest` `cargo build --release` | `.github/workflows/**` | workflow green on PR | tests & CI: `pi` | T0 |
| T4 | Live runs view: run list, VirtualList log pane, connection indicator | `app/src/views/live.rs` | `cargo test -p app live` | UI: `agy` | T1, T2, layout ticket 08 |
| T5 | Fleet view: DataTable plus coordinator strip | `app/src/views/fleet.rs` | `cargo test -p app fleet` | UI: `agy` | T2, ticket 08 |
| T6 | Plans / Assessments / Coordination read views | `app/src/views/policy.rs` | `cargo test -p app policy` | UI: `agy`, run after T5 | T2, ticket 08 |
| T7 | Integration tests against a fake SSE server: reconnect, a `bootId` change, replay gap → snapshot | `crates/a2m-client/tests/**` | `cargo test -p a2m-client --test sse` | tests & CI: `pi` | T1 |
| T8 | Independent review of the merged Phase-1 diff | — | review report | review: `codebuddy` | T4–T7 |

T4–T6 wait on the layout prototype (ticket 08). T1 auth wiring assumes PRD R9's provisional transport until
ticket 05 closes.

## Dispatch readiness (checked 2026-12-06)

- **Blocked:** no lane in `docs/agents/fleet.json` declares `capabilities` or `generalist: true`. Under the lane
  rules every lane is ineligible for typed tasks until that changes.
- **qwen** has no lane in this project.
- T0 is orchestrator foundation work and has to land before any wave.
