# open-agent2mind as a plugin: standalone and add-in hosts

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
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
