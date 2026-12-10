# Task: oa2m-arch T1 — Architecture graph model and layout (A1+A2)

## Goal
Implement `build_graph` and `layout` in `app/src/architecture.rs` so the Architecture view can draw one project's
topology: coordinators, lanes, agents, providers, with state tones and notice rings. Pure, GPUI-free, fully unit tested.
Plan: `docs/spec/architecture-graph-plan.md` (operator decisions 2026-12-10: A1+A2, one project selector, providers row included).

## Context
- Relevant files: `app/src/architecture.rs` (types, signatures and the rules in the doc comments are the spec),
  `app/src/model.rs` (`ProviderRow`, `KeyState`, `ProjectRow`), `app/src/state.rs` (`FleetRow`), `app/samples/fleet.json`,
  `app/samples/providers.json`, `app/samples/projects.json`, `app/samples/notices.json`, `app/src/sample.rs`.
- Pattern to copy: pure functions plus standalone test crate via `#[path]`, e.g. `app/tests/providers.rs`, `app/tests/model.rs`.
- Skills to load: none.
- Facts: the server sends no coordinator state, so coordinators are tone Idle and detail values it lacks are `None`.
  Never invent values. Node ids are exactly `coord:<name>`, `coord:hermes`, `coord:jev`, `lane:<lane>`, `agent:<agent>`, `provider:<id>`.
  If the project orchestrator is "hermes" or "jev", do not emit a duplicate node. Sort lanes, providers by name; agents keep `project.workers` order.
  Detail rows: agent: Model, Lane, Provider, Status; lane: Agents (count); provider: Key state, Endpoint, Last checked, Models (count); coordinator: Role.

## Scope
- In scope: bodies of `build_graph` and `layout` in `app/src/architecture.rs`; new test file `app/tests/architecture.rs`.
- Out of scope — do NOT touch: the signatures, types and constants in `app/src/architecture.rs`, any view, `state.rs`, `main.rs`
  (the `mod architecture;` line already exists), samples, other tests.

## Acceptance criteria
- [ ] Tests built from the sample fixtures and small hand-made rows cover: node/edge counts, id format, tone rules for agent, lane and provider,
      ring on matching notice only (dismissed or other-project notice gives no ring), agent missing from fleet, provider missing from providers,
      orchestrator named hermes (no duplicate), dedupe of edges, determinism (same input gives equal output).
- [ ] Layout tests: rows in the documented order, no overlapping rectangles, centered rows, wrap into bands when narrow, empty graph gives zero-size layout.
- [ ] No new dependencies; existing tests, clippy and fmt still pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/architecture.rs, app/tests/architecture.rs
- Match existing code style; no unrelated refactors.
- Ambiguity: choose the simplest option and note it at the end of your output.
