# Orchestrator settings data and channels

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md)
Map: [open-agent2mind](MAP.md)

## Question

Where does the native settings page get its data, what happens to the dashboard's own Settings tab, and
which channel does each kind of client use?

Facts (2026-12-18): agent2mind's dashboard has a **Settings** tab ("AI Models & Agent Roles": model
assignments, orchestrator / decision / reviewer profiles, providers, test all, save, restore), backed by
`/api/roles`, `/api/roles/save`, `/api/roles/orchestrator-profiles` (GET/POST),
`/api/roles/decision-profiles`, `/api/roles/reviewer-profiles`; `public/roles.js` is 2,254 lines.

Proposals carried over from the previous ticket (not yet answered):

- **Hide the dashboard's Settings tab in the shell only**, detected via `window.__TAURI__` like the
  command-deck chrome; unchanged in a plain browser. The native page replaces it in the shell.
- **Reuse the engine:** the native page reads agent2mind's `/api/roles*` through the Core's proxy; the
  Core adds only score, trial, JEV verdict and waiver.
- **Storage:** the orchestrator role in `orchestration.json` references an existing orchestrator profile;
  the eligibility record sits beside that reference. Profiles stay agent2mind's; eligibility is the Core's.
- **Channels:** front ends use HTTP + SSE (the existing live feed, over the SSH tunnel on Windows);
  agents use MCP; both doors call the same Core functions. The operator wants this to feel smooth.
