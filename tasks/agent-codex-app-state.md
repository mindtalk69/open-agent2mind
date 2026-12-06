# Task: S1 — AppState entity (offline sample feed, connection status, one start() seam)

Plan: `oa2m-phase1` revision 2 (docs/spec/phase1-build-plan.md). Contract: `docs/spec/app-state-interface.md` (read it first; do not edit it).
Files: app/src/state.rs, app/src/main.rs, app/Cargo.toml, app/tests/state.rs, Cargo.lock
Capabilities: core Rust, GPUI entities, async. Impact: moderate (all views read from this).

## Goal
`AppState`, a GPUI entity that owns all domain data the views show, exactly as specified in the contract. It is filled
from the embedded samples (`app/samples/*`, `a2m-model`) when offline, and has one `start(cx)` seam that will later
drive `a2m-client`. After this task nothing else in the app changes; later tasks (S0, T4–T6) build views on it.

## Context
- Pattern to copy: `app/src/sample.rs` (fixtures, `live()` store, `fleet()`, `plans()`), `crates/a2m-model/src/lib.rs`
  (`LiveStore`, `live_rows`, `plan_rows`, `assessment_rows`, `NoticeTracker`), `crates/a2m-client/src/live.rs` (`Client::live`).
- Move `FleetRow` from `sample.rs` into `state.rs`; re-export so `sample.rs` and `views/fleet.rs` still compile unchanged
  (`pub use crate::state::FleetRow;` in sample.rs is acceptable).
- Coordination has no typed model yet: define `CoordinationEntry { id, at, summary: String }` in state.rs and fill the sample
  list from a new `app/samples/coordination.json` (3 entries).
- `AppState::log(run_id)` returns the sample lines for any run (the same 500-line style as `views/live.rs`, generated).
- `start(cx)`: a named method that, for now, sets status to `Offline` when no config is given and returns; the network
  wiring is a TODO-free stub documented in the method comment (real wiring is a later task). Do not call it from `render`.
- Read gpui-kit Coding Guides (https://gpui-kit.com/docs/coding-guides.md): state ownership, async, no state mutation in render.

## Scope
- In scope: the types and methods in the contract; `mod state;` in `main.rs`; unit/UI tests.
- Out of scope — do NOT touch: `app/src/views/**`, `crates/**`, `.github/**`, `docs/**`, any `Cargo.toml` dependency except none new.

## Acceptance criteria
- [ ] Public surface matches the contract signatures exactly (names, argument and return types).
- [ ] `AppState::sample` returns 4+ runs, 8 fleet rows, 3 plans, 2+ assessments, 3 coordination entries, status `Offline`.
- [ ] `StateEvent::Changed` is emitted once per coherent update; a test subscribes and counts.
- [ ] No `unwrap` on fixture parsing outside tests; no network, token or secret handling anywhere.
- [ ] `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all pass.

## How to verify
```bash
cargo test -p app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- No new dependencies. Don't change public APIs outside `app/`. Match existing style; no unrelated refactors.
- If ambiguous, choose the simplest option and say so in a note at the end.
