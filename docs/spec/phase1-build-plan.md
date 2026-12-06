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

## Status (2026-12-06)

| id | State | Notes |
|---|---|---|
| T0 | merged | orchestrator; reviewed in R1 |
| T1 | merged + fixed | codex (copilot lane unverified); R1 found 4 blocking issues, fixed in T1-fix (codex), gate review accept |
| T2 | merged | codex (omp lane unverified) |
| T3 | merged | codex after 3 pi failures (lane pin, supervisor PATH, provider binding — all fixed) |
| T7 | merged | pi hit an Azure 429; Hermes reassigned to codex; gate review accept |
| R1 | merged | codebuddy review of T0–T3: `docs/reviews/oa2m-phase1-wave1-codebuddy.md` |
| W1-07 | merged | codex (Hermes pick over pi); lavapipe in Linux CI; gate review accept; probe unverified until CI runs |
| T4a | merged | codex: gpui-kit app shell with sample data (ticket 08 prototype); R2 codebuddy review, A-01/A-02 fixed; MSRV raised to 1.100 for GPUI |
| T4–T6 | waiting | operator's layout notes from running T4a on Windows (ticket 08) |
| T8 | waiting | after T4–T6 |

Open: nothing pushed yet, so the CI jobs (incl. the lavapipe probe) have not run on GitHub. Only codebuddy declares a lane capability (`review`);
copilot and omp lanes still need a first verified run; qwen has no lane. Hermes cannot accept T1/T2/T3's
original records (review gate held for a shortfall never re-runs) — an agent2mind fix, not blocking.
