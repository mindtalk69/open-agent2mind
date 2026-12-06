# Task: D3 - AppState selectors and samples for the design screens

Plan: `oa2m-design` rev 1. Read first: `docs/spec/app-state-interface.md` including **Amendment A1** (the types and selectors
you implement, exactly as written), `app/src/state.rs`, `app/src/sample.rs`, `app/tests/state.rs` (pattern to copy), `app/samples/fleet.json`.
Workers have no network. Do not change the contract; if it cannot be met, say so at the end.

Files: app/src/model.rs, app/src/state.rs, app/src/sample.rs, app/src/main.rs, app/samples/providers.json, app/samples/projects.json, app/samples/tooling.json, app/samples/orchestrators.json, app/samples/notices.json, app/samples/dispatches.json, app/samples/fleet.json, app/tests/state.rs, app/tests/model.rs
Capabilities: Rust, serde. Impact: moderate (shared by D4-D8).

## Goal
1. New `app/src/model.rs` with the A1 types (derive `Clone, Debug, Deserialize, PartialEq, Eq` where serde-able) and the pure
   `pub fn rule_matches(rules: &[OrchestratorRule], project: &str, task_type: &str, difficulty: &str) -> Option<usize>`
   (first match in order wins; `Anything` always matches; `TaskTypeAndDifficulty` needs both).
2. `AppState` stores and exposes every new selector from A1, loaded from `app/samples/*.json` in `AppState::sample` exactly like
   the existing fleet sample (compile-time include). `FleetRow` gains the A1 fields; new fields use `#[serde(default)]`
   so existing code and tests compile unchanged. Update `app/samples/fleet.json` to 17 agents with the A1 fields (statuses: 13 ready,
   qwen and omp `ModelDrift`, freebuff and kilocode `NeedsSetup`; keep existing agents already in the file).
3. Samples use the design's shape: 11 providers (azure-openai with 12 models and key Accepted; openai with key Rejected;
   others Accepted), 17 projects (agent2mind 12 workers, sapa-bnn 12, bais-malware 7, bedool 6 with 1 stale lane, a few with
   no workers), tooling for 9 projects and 17 agents (4 not registered), 4 orchestrator profiles and the 4 ordered rules from
   `docs/spec/desktop-design-2026-12-06.md`, 4 notices (drift, rejected key, pi no verdict, kilocode no lane), 5 recent
   dispatches, summary 3/2/14/1/9. `server_label()` returns "mlk-server". Plain sample data, no real secrets or keys.
4. `mod model;` in `main.rs` (only that line).

## Acceptance criteria
- [ ] `app/tests/model.rs`: `rule_matches` returns the right index for the four design rules (sapa-bnn -> 0; ui task -> 1;
      docs + moderate -> 2; docs + difficult -> 3 ("anything else"); unknown -> last), and None for an empty list.
- [ ] `app/tests/state.rs` extended: every new selector returns the sample counts above; `fleet()` has 17 rows with 13 `Ready`;
      existing tests untouched and passing; state still keeps last good data offline.
- [ ] `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` pass.

## How to verify
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

## Constraints
- Do not edit views, theme, `docs/**`, crates, workflows. No new dependencies. No `#[ignore]`, no deleted tests.
