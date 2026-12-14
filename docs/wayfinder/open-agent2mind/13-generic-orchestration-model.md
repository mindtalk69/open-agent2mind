# Generic orchestration model

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [Plugin and add-in hosts](10-plugin-and-addin-hosts.md)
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

## Grilling (operator, 2026-12-14) — all recommendations accepted

1. **Storage:** a new per-project file in the repo, `docs/agents/orchestration.json`, beside `fleet.json`.
   It holds the template name, which role kinds are on, who fills each (references into the Strategy
   roster, not copies), the cost policy and per-project overrides. The Core reads `fleet.json`,
   `roles.json` and `strategy.json` and derives a **Full** orchestration from them when no file exists,
   so agent2mind keeps working and nothing is migrated. The Core owns `orchestration.json`; agent2mind
   never rewrites it (one owner per state file).
2. **Flow shape:** every role kind except the dispatcher and the gate can be off, and an off role's step
   disappears from the flow (no stubs). Solo = one agent is orchestrator and worker, tests are the gate,
   and reviewer ≠ implementer is met by a second model pass or the operator. Standard = orchestrator,
   workers, gate (tests and scope check). Full adds broker (Hermes), JEV and an independent reviewer.
3. **Changing mid-run:** orchestrations are versioned (integer revision, as plans are). A Dispatch records
   the revision it started under and finishes on it; new dispatches use the latest. An edit that would
   break an invariant for a queued task returns that task to the orchestrator. Cost-cap changes apply to
   new dispatches immediately.
4. **Cost data:** price comes from cached external evidence (Artificial Analysis, then modelgrep; source and
   `fetchedAt` kept), with an optional operator override in the orchestration file. Spend is tokens recorded
   per Dispatch × price, summed per project. An unknown price is "unknown", never zero: with a hard cap the
   dispatch stops and asks; with no cap it proceeds and shows "cost unknown". Prepaid or subscription lanes
   count as zero marginal cost against a quota.
5. **Editing surface:** Phase 1 displays the active orchestration, template, role fillers and cost-to-date
   read-only. Changes are made by editing `orchestration.json` (or a Core CLI command); the Core validates
   and rejects invariant violations with a clear message. The edit form in the desktop and web front-ends
   comes after scoped tokens and calls the same validator.

## Resolution (2026-12-14)

An Orchestration is a versioned, Core-owned `docs/agents/orchestration.json` per project, referencing the
Strategy roster; absent that file the Core derives Full from today's files. Light templates drop optional
role kinds and their steps; the dispatcher, the gate and reviewer ≠ implementer always hold. In-flight
Dispatches finish on the revision they started under. Cost uses external-evidence prices and logged spend,
treating unknown price as unknown. Phase 1 is read-only display; editing is by file now and by UI after
scoped tokens.
