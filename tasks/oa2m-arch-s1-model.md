# Task: oa2m-arch S1 — port arch-model.js derivations to Rust

## Goal
Implement every `todo!()` body in `app/src/arch_model.rs`, a faithful port of agent2mind `public/arch-model.js` (plus the few
live-store.js / app.js helpers named in the doc comments), so the native Architecture view (S2) can show exactly what the web view
shows. Plan: `docs/spec/architecture-graph-plan.md` section 9 (revision 2). No UI work in this task.

## Context
- Source of truth (read-only, do NOT edit): `/home/orca/projects/agent2mind/public/arch-model.js` (all of it),
  `/home/orca/projects/agent2mind/public/live-store.js` (`LIFECYCLE` L24-40, `isActive` L126, `scopeTasks` L698, `bucket` ~L705-743,
  `countsFor` L744, `coordinationFor` L410-436), `/home/orca/projects/agent2mind/public/app.js` (`providerOf` L2304-2325 and the `ORID`
  helper it calls, `archProjectChecked` L2382, `archLaneRows` L2386 + `projectLaneData`, `archCards` L2398-2449, `buildArchModel`
  L2451-2499, `archOverall`), JS tests `/home/orca/projects/agent2mind/test/architecture-model.test.mjs` and `live-store.test.mjs`.
- Interface: `app/src/arch_model.rs`. Every pub type, field, fn signature and const is fixed: do NOT change them. Doc comments name the
  JS function and lines for each body. Remove `unused_variables` from the `#![allow(...)]` line once all bodies exist (keep `dead_code`).
- Port rules (also in the module doc): same branches, precedence, strings, limits and slice counts as the JS; `planState`, `planEntry`,
  `deploy` and project `activity` are always absent (take their "absent" path); missing/malformed JSON reads like JS `undefined`.
- Live types: `a2m_api::{Task, Lifecycle}` (`crates/a2m-api/src/live.rs`); `Lifecycle::is_terminal`, `rank` exist. `Task.project`,
  `Task.agent`, `Task.lifecycle` are what `bucket`/`scopeTasks` read (`sourceKind` = project scoping as in `countsFor` default).
- Pattern for an app-crate test that includes a module by path: `app/tests/architecture.rs` (top of file).
- Skills: none required (pure Rust); report any you use.

## Scope
- In scope: `app/src/arch_model.rs` bodies (and private helpers inside it), new `app/tests/arch_model.rs`.
- Out of scope — do NOT touch: any other file (no views, no state.rs, no Cargo.toml, no other tests), the agent2mind repo.

## Acceptance criteria
- [ ] No `todo!()` left in `app/src/arch_model.rs`; signatures unchanged (`git diff` shows only bodies, private helpers and the allow line).
- [ ] `app/tests/arch_model.rs` ports every case of `architecture-model.test.mjs` that is reachable with planState/deploy/activity absent
      (agent states incl. capacity/headroom/dispatchable/not-ready/missing, latest from health, metrics ≤4, blockers, availability, task index,
      recorded-plan stage, exception banner incl. close + 8 h stale, overall incl. stale/connecting/exec buckets, routePath strings verbatim,
      edgeScale, Hermes order/returns/tasks/coordination override, JEV not-observed vs observed-and-active, reviewer, collaboration summary,
      fleet-wide capacity labels) with the same expectations; plus tests for `exec_counts`, `coordination_for` (project present / missing /
      no `projects`), `short`, `result_tone`, `tone_from_str`, `derive_cards` (fleet + project), and `derive` end-to-end on a small fixture.
      List any JS case you skipped and why at the end of your output.
- [ ] Workspace tests, clippy and fmt pass.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

## Constraints
- Files: app/src/arch_model.rs, app/tests/arch_model.rs
- No new dependencies. Match existing style; no unrelated refactors.
- Ambiguity: choose the simplest faithful-to-JS option and note it at the end of your output.
