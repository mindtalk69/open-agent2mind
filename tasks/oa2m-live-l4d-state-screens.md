# Task: oa2m-live L4d - Providers, Projects and Tooling from the real server (all from /api/state)

Plan: oa2m-live r1, L4 (step 3, part 1 of 2). Input: docs/spec/live-data-gaps.md sections 1.2, 1.3, 1.4. Read-only (PRD R8).
Pattern to copy: `fleet_update` and the `Route::State` feed in app/src/state.rs (merged in L4c). Do NOT add a second /api/state request:
extend the existing State feed so one response produces Fleet, Providers, Projects and Tooling updates (e.g. `fleet_update` becomes
`state_updates(&Value) -> Vec<FeedUpdate>` or add sibling pure functions called from the same closure; keep each mapping a small pure function).
A field the server does not send must show "unknown", never an invented "missing"/"installed" value.

Files: app/src/state.rs, app/src/model.rs, app/src/views/projects.rs, app/src/views/tooling.rs, app/tests/state.rs, app/tests/live_connection.rs, app/tests/projects.rs, app/tests/tooling.rs, app/tests/providers.rs
Capabilities: Rust, tests, GPUI views (small). Impact: moderate. Do not change crates/**, other views, or sample JSON.

## Model change (orchestrator decision)
- `DocPresence` gains `Unknown`; `ToolState` gains `Unknown`. Views: `Unknown` renders as an em dash ("—", docs summary word "unknown"),
  styled muted (not the warning style used for Missing); it is not counted as missing. Existing variants and sample data unchanged.

## Mapping (live mode only)
Providers (`providers.providers[i]`, same object as /api/providers):
- id=`id`; label=`label`, fallback `kindLabel`, fallback id; key_state: `validation.ok==false`->Rejected; `validationStatus=="accepted"`->Accepted; anything else->Unknown;
  model_count=`models.len()`; endpoint=`endpoint` (empty->None); masked_key/key_source/fingerprint=`credential.masked/source/fingerprint`; last_checked=`validation.validatedAt`.
- models: each element is a string or `{id}` -> `ModelUse.model`; `used_by` = first `"<agent> · default"` found in `providers.bindings[].providerModels[model]` for that provider (see gap doc), else None.
- bound_agents: for each binding with `provider==id` -> (agent,"Default"); binding whose `fallback` contains id -> (agent,"Fallback"). The "Role" kind needs /api/roles and is L4e: do not add it.
Projects (`scan.projects[i]`):
- name; workers=`fleetAgents` (strings; absent->[]); orchestrator=`fleet.policy.orchestrator`, else `strategy.projects[name].policy.orchestrator`, else "" (the default-profile fallback is L4e);
  docs=[Schema=`docs.fleet`, Index=Unknown, Log=`docs.log`, Glossary=Unknown]; bool true->Present, false->Missing, key absent->Unknown;
  has_lanes=`hasFleet` && `fleet.lanes` non-empty (`hasFleet` alone when `fleet` absent); in_apply=`strategy.projects[name].apply`==true; stale_lanes=0 (the real count is L4e).
Tooling: ProjectTooling per project: rtk=`tooling.rtk`, codex_hook=`tooling.codexHook` (bool true->Installed, false->Missing, absent->Unknown);
  exploration_policy=`agentsPolicy||claudePolicy` (both absent->Unknown); jcodemunch=Unknown always (server lacks it).
  AgentTooling: from the first project's `tooling.tokeneconomizer.agents` object (name -> bool), sorted by name; none -> [].
A response with `ok:false`, or without `scan`, is ignored (previous rows kept). Missing/odd keys default, never panic.
Connect clears all of these (already `*self = Self{..}`); the `changed` check in `connect` must also consider providers/projects/tooling being non-empty.

## Tests (no test deleted or weakened; fake server only)
- Pure mapping tests with a fixture shaped like the real /api/state: provider with credential+validation (accepted, rejected, other), string and `{id}` models, Default and Fallback binding,
  project with/without fleet, docs bool true/false/absent, strategy fallback for orchestrator, tooling true/false/absent, tokeneconomizer agents.
- live_connection: after one /api/state response the entity exposes providers, projects, tooling, fleet; a 500 keeps them empty.
- View tests: Unknown doc/tool renders "—"/"unknown", not "missing".

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
