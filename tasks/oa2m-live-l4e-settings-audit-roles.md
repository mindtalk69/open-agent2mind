# Task: oa2m-live L4e - Settings, stale lanes, default orchestrator, Role bindings, Unknown view tests

Plan: oa2m-live r1, L4 (step 3, part 2). Input: docs/spec/live-data-gaps.md 1.2-1.5 and section 2. Read-only (PRD R8).
Foundation already committed by the orchestrator: `Route::ProjectsAudit`, `Route::OrchestratorProfiles`, `Route::Roles` in crates/a2m-api (do not edit crates/**).
Pattern to copy: the `document_feed` + pure mapping functions for `Route::State` in app/src/state.rs (L4c/L4d). Keep mappings as small pure functions on `serde_json::Value`.
A field the server does not send stays empty/None and renders an em dash. Never invent values.

Files: app/src/state.rs, app/src/model.rs, app/tests/state.rs, app/tests/live_connection.rs, app/tests/projects.rs, app/tests/tooling.rs, app/tests/settings.rs, app/tests/providers.rs
Capabilities: Rust, tests. Impact: moderate. Do not edit views except where a test needs nothing; do not change sample JSON.

## Feeds (each its own `document_feed`; a failed or slow route must not affect the others; the audit is slow when cold, the client already allows 45 s)
1. `Route::OrchestratorProfiles` -> `{ok, profiles:{id:{agent,model,...}}, default}`: `Vec<OrchestratorProfile>` sorted by id: id, runtime=`agent`, model,
   is_default=(id==default), role_check="" (server lacks it; renders "—"), projects=count of live projects whose effective orchestrator == id.
   `orchestrator_rules` stays empty in live mode (server lacks it).
2. `Route::ProjectsAudit` -> `projects[name].summary.stale` (int) -> `ProjectRow.stale_lanes` by name; projects absent from the audit, or entries with an `error`, keep 0.
3. `Route::Roles` -> role bindings used only for provider `bound_agents`: for each role binding whose provider == provider id add (role name, "Role"). Read the real shape
   from docs/spec/live-data-gaps.md 1.2 and the L3 notes; if the response lacks a recognisable `roles` object, add nothing.
Default orchestrator: `ProjectRow.orchestrator` falls back to the profiles `default` when the project policy omits it (apply when profiles arrive; recompute rows).
Because rows come from several routes, keep raw inputs in AppState and rebuild the derived rows in one `refresh_*` step (like `refresh_live_views`), so route arrival order never matters.

## Also (carried over from L4d review)
- Add view/render tests that a project with `DocPresence::Unknown` renders "—" and aria "unknown" (not "missing"), and `ToolState::Unknown` renders "—" (app/tests/projects.rs, tooling.rs).

## Tests (no test deleted or weakened; fake server only)
- Pure mapping tests: profiles (default flag, runtime rename, count by effective orchestrator incl. default fallback), audit (stale, missing, error entry), roles (bound agent "Role", unrecognised shape).
- Order independence: apply State, audit, profiles, roles in two different orders -> identical rows.
- live_connection: each new route served -> screens populated; 500/404 on one route leaves the others working.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
