# Agent-to-UI protocols (A2UI, AG-UI) in the shell

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Should open-agent2mind let agents render UI through A2UI, stream live events to the dashboard through AG-UI,
or neither, and in which layer does the code live?

Facts (2026-12-18, checked against Context7 `/websites/a2ui`, `/applegrew/a2ui-rs`, `/ag-ui-protocol/ag-ui`;
summarised from the vendors' own docs, not independently confirmed):
- **A2UI** is a declarative UI protocol. The agent sends `updateComponents` and `updateDataModel` messages; the client
  sends `action` messages back. It is **transport-agnostic**: SSE, WebSockets, HTTP streaming, gRPC, or AG-UI, A2A, MCP.
  Web renderers exist (React, Angular, Lit, Flutter and more) plus `@a2ui/web_core`; agent SDKs for Python and TypeScript.
- **The catalog is the guardrail.** The builder lists the components and functions the agent may use. The server checks
  every message against the catalog before sending, and each client implements exactly that catalog, so the agent can
  only ask for what the client knows how to draw. Actions are what a press records, decided by the builder.
- **Rust:** no official SDK, but a community toolkit exists, `a2ui-rs` (github.com/applegrew/a2ui-rs): typed messages,
  catalog negotiation, schema validation, builders; A2UI v0.9, v0.9.1 and stable **1.0**. It is stateless server-side
  code, not a renderer. Maturity and maintainers not assessed.
- **AG-UI** is an event protocol (`RUN_STARTED`, `TEXT_MESSAGE_*`, `TOOL_CALL_*`, `STATE_SNAPSHOT`, `STATE_DELTA`,
  `RUN_FINISHED`, `RUN_ERROR`, ...) over SSE, WebSockets or HTTP. It has an **A2A integration** (`@ag-ui/a2a`) that turns
  A2A messages, task status updates and artifact chunks into AG-UI events: the adapter ticket 31's note imagined already
  exists, in TypeScript.
- Our Tauri shell loads the agent2mind web dashboard from the server, no copy of `public/`
  ([spec](../../superpowers/specs/2026-12-12-tauri-shell-design.md)). So a renderer would live in the dashboard (Node
  repo), not in a new Tauri React frontend; the "scaffold a Tauri React app" route does not apply.
- The Core is Rust and the A2A gateway ports later ([28](28-a2a-gateway.md)). The Core would pass payloads through; if it
  ever builds A2UI messages itself, `a2ui-rs` is the candidate.
- AP2 and X42 as described in the operator's notes look like payment protocols (AP2, x402), not control planes. Not
  checked here; out of scope.

Decide:
- **Need:** which agent surfaces would use agent-rendered UI (Proposals, approvals, question routing), or none yet.
- **Layer:** renderer in the web dashboard; Core only forwards (and frames as untrusted, like ticket 28's caller text).
- **Trust:** agent-supplied UI is untrusted input; which catalog components are allowed, and no actions that
  reach `operate` or `settings` scopes without operator confirmation.
- **AG-UI vs the existing SSE live feed:** whether an adapter adds anything the live feed does not.
- **Order:** ticket 31 is closed (spec v1, Node fixed first), so the A2A contract is settled.

## Decisions (2026-12-18, operator)

1. **Need:** none yet. No Phase 1 surface needs agent-drawn UI; the Proposals tab and the Settings page stay fixed
   screens. Nothing is built for A2UI.
2. **Trust (applies if a surface is added later):** a catalog allowlist that open-agent2mind owns, and no scope
   actions. An A2UI `action` may only return data to the agent; it never calls `operate` or `settings` endpoints.
   Those stay in our own screens with operator confirmation. Agent text stays framed as untrusted, as in ticket 28.
3. **AG-UI:** no adapter. The existing SSE live feed keeps driving the dashboard; revisit only when a third-party
   AG-UI front end or tool must connect (the TypeScript `@ag-ui/a2a` integration already converts A2A events).
4. **Layer (recorded constraint, not built):** any renderer lives in the web dashboard (Node repo), since the Tauri
   shell loads it from the server. The Rust Core only forwards A2UI payloads; if it ever builds them, the community
   `a2ui-rs` crate (A2UI 1.0) is the candidate.

## Resolution (2026-12-18)

No A2UI or AG-UI work in Phase 1. If agent-rendered UI is wanted later, it uses a fixed catalog, returns data only, and
renders in the dashboard with the Core forwarding. The SSE live feed stays the dashboard's event channel.
