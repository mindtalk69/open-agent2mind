# agent2mind API and data-contract inventory

Type: `wayfinder:research` · Status: open · Assignee: — · Blocked by: —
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
