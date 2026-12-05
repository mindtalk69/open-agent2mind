# agent2mind API and data-contract inventory

Type: `wayfinder:research` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

What exactly would a Phase-1 desktop client consume from agent2mind, and which contracts must the
Rust core preserve? From the local code (`src/server.mjs` and its routes, `public/app.js`,
`public/live-store.js`, `docs/LIVE-SYNC.md`, `docs/REMOTE.md`, `mcp/`), list:

- every HTTP endpoint: method, path, request and response shape, the dashboard view that uses it,
  read or write;
- the live-update mechanism (SSE or polling) and its event types;
- auth (`A2M_TOKEN`, loopback binding) and remote-access options;
- the on-disk files that act as contracts (`data/*.json`, `fleet.json`, `ROUTING-LOG.md`) and who
  writes each one;
- which endpoints are thin reads and which embed policy logic (plan, assessment, delegation gates),
  as input to deciding the porting order.

This is a local-resource investigation; cite `file:line`.

## Resolution (2026-12-06)

- **Routes:** 77 HTTP routes in one handler (`src/server.mjs:502-1607`, agent2mind `c8666ed`); about 20
  of them serve agents, the CLI or hooks rather than the dashboard.
- **Live updates:** one SSE stream, `GET /api/live/stream`, with `snapshot`, `patch`, `connection` and
  `heartbeat` events. Updates carry a `seq`, a `revision` and a `bootId`, with a 200-message replay
  buffer. `GET /api/live/state?since=` is the polling twin. Other tabs poll; `/api/state` is the
  expensive aggregate every tab needs.
- **Auth:** one shared `A2M_TOKEN` (Bearer header, `?token=` query or cookie), with no scopes and no
  read-only token. Production is the token over Tailscale Serve on port 8444. Without a token the
  server is loopback only.
- **Policy gates are not writable over HTTP.** Plan, assessment, delegation and coordination writes come
  from the CLI, the supervisors and the stdio MCP server (13 tools, which import the code directly).
  Porting the HTTP server does not move the gates; a port must keep the file formats or move the
  writers too.
- **Riskiest write endpoints:** `POST /api/apply`, `/projects/:name/deploy`, `/architect`,
  `/projects/agents`, `/providers/assign-batch` and `/providers/apply`, `/roles/apply`, `/tooling`.
- **Thin reads for Phase 1:** live feed, runs, coordination, plans, assessments, `fleet.json`, context and
  activity, version, roles, providers.
- **Contract files and their writers:** see the findings.
- **Found in passing, outside this map:** with no token, loopback mode has no cross-site request
  protection (JSON is parsed whatever the content type; only `/api/notices/dismiss` checks `Origin`).
  `docs/REMOTE.md` says `x-frame-options: DENY`, but the code sends `SAMEORIGIN`.

Findings: [`docs/research/agent2mind-api-inventory.md`](https://github.com/mindtalk69/open-agent2mind/blob/research/agent2mind-api-inventory/docs/research/agent2mind-api-inventory.md)
on branch `research/agent2mind-api-inventory` (238e377).
Not covered: the Orca plugin's consumer on port 7417.
