# open-agent2mind as a plugin: standalone and add-in hosts

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Operator direction (2026-12-10)

The product is **open-agent2mind**, standalone and based on agent2mind. Beyond the native desktop app,
the operator wants it usable as a **plugin**: run our own model architecture by ourselves (self-hosted),
or as an add-in inside **Orca**, **T3** and **VS Code**. This ticket keeps that goal on the map until it is
decided how.

## Question

How does open-agent2mind ship as a plugin for several hosts while staying one product?

- **Shared core:** which parts become host-independent crates (domain model, `arch_model`, live client
  `a2m-client`/`a2m-api`/`a2m-model`), and which stay in the GPUI app.
- **Hosts:** what each one can embed and in what language (Orca plugin API, T3, a VS Code extension
  needing TypeScript/webview or a language-server-style sidecar); which one comes first.
- **Rendering per host:** native GPUI where possible; for webview-only hosts, whether to serve the same
  derived model over a local API instead of re-porting views.
- **Self-hosted mode:** the Rust core replacing the Node service (see the map's cutover item) versus the
  plugin staying a client of agent2mind.
- **Auth and scopes:** plugin hosts need the scoped tokens the map already lists as a prerequisite.

## Constraints already decided

- Keep domain logic GPUI-free and pure (architecture revision 2 does this for the Architecture model).
- No GPL dependencies in the core (one reason BUI was rejected).
- Read-only until scoped tokens exist.

## Facts found (2026-12-12)

- **Orca:** plugin panels are sandboxed web frames; the existing `agent2mind-orca` plugin vendors the
  agent2mind web dashboard and bridges `/api/*` reads through a trusted worker. Read-only (a frame cannot POST).
- **VS Code:** extensions are TypeScript; custom UI is a webview (HTML).
- **T3 Code:** early web GUI and desktop app for coding agents; no documented plugin API found.
- So every add-in host renders web; none can embed the GPUI window.

## Grilling round 1 (operator, 2026-12-12) — all recommendations accepted

1. **A headless Rust core is the product.** It holds the domain model, the derived view models and
   the agent2mind client, and serves them over a local API. The GPUI app and every web plugin are
   front-ends of that core; only drawing is redone per host.
2. **Self-hosted** means running open-agent2mind standalone against agent2mind now; the Rust core
   replacing Node is the long-term target and stays in the map's cutover item.
3. **Hosts in order:** Orca first (existing plugin, repoint its panel at the core), then VS Code;
   T3 parked until it publishes an extension surface.
4. **The spec records constraints, not a plugin build plan;** plugins are a phase after desktop Phase 1.
   **Operator addition:** the orchestration model itself must become **generic and dynamic**: the operator
   and other users define orchestrations per project (which roles, which agents and models fill them),
   sized to the platform's complexity and cost. Sharpened in round 2.

## Grilling round 2 (operator, 2026-12-12) — all recommendations accepted

5. **Orchestration** is a new term: per project, the role kinds in play, who fills each, the flow and
   the cost policy. It draws on the Strategy roster; Strategy stays.
6. **Fixed role kinds** (orchestrator, broker, gate, worker, reviewer); users choose which are on and who
   fills them. The core enforces three invariants: one dispatcher, a gate before merge, reviewer ≠
   implementer.
7. **Templates plus per-project overrides:** Solo, Standard, Full (Full = today's setup).
8. **Cost** = prefer the cheapest capable model by default, plus an optional hard cap per project that
   stops the dispatch and asks; never a silent downgrade.
9. **Users** = one person per install for now; several people sharing one instance waits on remote
   access/auth and scoped tokens.
10. The orchestration design moves to its own ticket,
    [Generic orchestration model](13-generic-orchestration-model.md).

Terms recorded in `CONTEXT.md`: Orchestration, Role kind, Orchestration template, Cost policy, Core.

## Resolution (2026-12-12)

open-agent2mind's product is a headless Rust **Core** serving the domain and view models over a local
API; the GPUI desktop app and web plugins (Orca first, then VS Code; T3 parked) are front-ends that
only draw. The spec records the constraints that keep plugins possible (GPUI-free core, local read
API, no GPL, scoped tokens before writes) and the Core exposes each project's Orchestration to every
host; plugins themselves are a phase after desktop Phase 1.
