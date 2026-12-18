# Agent-to-UI protocols (A2UI, AG-UI) in the shell

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should open-agent2mind let agents render UI through A2UI, stream live events to the dashboard through AG-UI,
or neither, and in which layer does the code live?

Facts (2026-12-18, operator-supplied, **not yet verified against primary sources**):
- A2UI: agents emit declarative JSON UI payloads; web renderers exist (`@a2ui/react`, `@a2ui/lit`,
  `@a2ui/angular`, `@a2ui/web_core`); agent SDKs exist for Python and TypeScript; **no official Rust SDK**
  (specs and a conformance suite only). It can ride on A2A, SSE or WebSockets.
- AG-UI: streams agent run events to a front end.
- Our shell (Tauri 2) loads the agent2mind web dashboard from the server, with no copy of `public/`
  ([spec](../../superpowers/specs/2026-12-12-tauri-shell-design.md)). So a renderer would live in the
  dashboard (Node repo), not in a new Tauri React frontend; the "scaffold a Tauri React app" route does not apply.
- The Core is Rust and the A2A gateway is ported later ([28](28-a2a-gateway.md)); with no Rust A2UI SDK, the
  Core would at most pass payloads through.
- AP2 and X42 as described in the operator's notes look like payment protocols (AP2, x402), not control
  planes. Verify before relying on them. They are out of scope here.

Decide:
- **Need:** which agent surfaces would use agent-rendered UI (Proposals, approvals, question routing), or none yet.
- **Layer:** renderer in the web dashboard; Core only forwards (and frames as untrusted, like ticket 28's caller text).
- **Trust:** agent-supplied UI is untrusted input; which catalog components are allowed, and no actions that
  reach `operate` or `settings` scopes without operator confirmation.
- **AG-UI vs the existing SSE live feed:** whether an adapter adds anything the live feed does not.
- **Order:** ticket 31 is closed (spec v1, Node fixed first), so the A2A contract is settled.
