# Generic orchestration model

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: [Plugin and add-in hosts](10-plugin-and-addin-hosts.md)
Map: [open-agent2mind](MAP.md)

## Question

How does a user define and change an **Orchestration** for a project, and how does the Core apply it?
Terms are in `CONTEXT.md` (Orchestration, Role kind, Orchestration template, Cost policy, Core).

## Settled in ticket 10 (2026-12-12)

- Orchestration draws on the Strategy roster; fixed role kinds (orchestrator, broker, gate, worker,
  reviewer); three invariants enforced by the Core (one dispatcher, gate before merge, reviewer ≠
  implementer).
- Templates Solo / Standard / Full plus per-project overrides; Full = today's setup.
- Cost policy: cheapest capable model by default, optional hard cap per project that stops and asks.
- One person per install for now.

## To sharpen

- **Storage and format:** where an orchestration lives (per project, e.g. beside or inside
  `docs/agents/fleet.json`, or in the Core's state) and how today's `fleet.json`, `roles.json` and
  `strategy.json` map onto it without breaking agent2mind while it stays authoritative.
- **Flow shape:** which steps each template has, which are optional, and what a "light" orchestration
  skips (e.g. no broker, no JEV) without breaking the invariants.
- **Changing an orchestration mid-run:** what happens to runs already in flight.
- **Cost data:** where prices and spend come from (provider credits, external evidence) and what happens
  when price is unknown.
- **Editing surface:** read-only display first (Phase 1 is read-only); where editing lives once scoped
  tokens exist.
