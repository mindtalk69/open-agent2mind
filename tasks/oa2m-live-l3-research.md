# Task: oa2m-live L3 - what the server sends for Fleet, Providers, Projects, Tooling, Settings, Dashboard

Plan: docs/spec/live-connection-plan.md (r1), step L3. Research only; no code.

Files: docs/spec/live-data-gaps.md
Capabilities: research, Rust reading. Impact: low (one document).

## Goal
A field-by-field map, so that task L4 can wire these screens without guessing. For each screen, say where each
displayed field comes from in the real server, or that the server does not send it.

## Inputs
- App side: `app/src/state.rs` (FleetRow), `app/src/model.rs` (ProviderRow, ProjectRow, ProjectTooling, AgentTooling,
  OrchestratorProfile, OrchestratorRule, Notice, Dispatch, Summary), `app/samples/*.json`, and the views in
  `app/src/views/`. Contract: `docs/spec/app-state-interface.md` (A1 lists every field and says fields the server
  does not send are `Option` and render as an em dash).
- Server side: the agent2mind source in `/home/orca/projects/agent2mind` (`src/server.mjs` routes, `src/scan.mjs`,
  `src/providers.mjs` and what they return; read, do not edit) and the real read-only routes on
  `http://127.0.0.1:7417` (GET only): `/api/state`, `/api/projects/<name>/fleet`, `/api/providers`,
  `/api/projects/audit`, `/api/tooling`, `/api/strategy`, `/api/roles/orchestrator-profiles`, `/api/version`.
- A route can be slow (up to about 10 s). Request each route once or twice, not in a loop.

## Rules
- Write field names, JSON types and short enum values only. **Never copy values** into the document: no keys, key
  fingerprints, masked keys, endpoints with credentials, file paths of secrets, tokens or other account data. Use
  placeholders like `<string>`. If a response contains a credential, do not print it anywhere, including logs.
- GET requests only. Do not use any token. Do not change any file except the one named in Files.
- Do not invoke skills. `export PATH="$HOME/.cargo/bin:$PATH"` if you need cargo (you should not).
- Write the document early and keep updating it.

## Deliverable: `docs/spec/live-data-gaps.md`
1. One table per screen (Fleet, Providers, Projects, Tooling, Settings, Dashboard): app field | server route and JSON
   path | type on the wire | conversion needed | status (`matches`, `needs-conversion`, `server-lacks`).
2. Routes the app does not read yet but needs, and routes whose shape the Rust `a2m-api` types do not cover.
3. Open questions for the orchestrator, and what you could not verify.

## How to verify
`test -s docs/spec/live-data-gaps.md`, and every one of the six screens has a table.
