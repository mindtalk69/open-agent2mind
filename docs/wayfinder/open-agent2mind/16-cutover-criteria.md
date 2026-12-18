# Cutover criteria and rollback

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

When does the Rust Core replace the Node agent2mind service as the authority, and how is that undone if it
goes wrong? Settled inputs: [Backend porting order and Node/Rust coexistence](07-backend-porting-strategy.md)
(Rust in front proxying to Node on loopback; port proxy and scopes, then the live feed, then jsonl reads,
policy writes last; one owner per state file; a black-box HTTP contract suite is the parity bar),
[Desktop-to-server access and auth](05-remote-access-auth.md), and
[Generic orchestration model](13-generic-orchestration-model.md) (the Core owns `orchestration.json`).

Decide:

- **Cutover unit:** is cutover one switch for the whole service, or per state file / route group (each port
  step is its own small cutover with its own rollback)?
- **Go criteria:** what must be true before a state file's ownership moves to the Core (contract suite green
  against both implementations, a soak period with the Core in front, no open parity diffs, operator
  sign-off) and who signs off.
- **Rollback:** how ownership returns to Node (front proxy flip, the file formats being the contract, the
  `.bak` backups agent2mind already writes) and what data written by the Core during the window must still
  be readable by Node; the rule for policy writes, which port last.
- **What counts as done:** when Node can be retired, including the MCP surface, supervisors and CLI tools
  that write the same files today, and the Orca plugin that reads the 7417 instance.
- **Production risk:** how a cutover avoids interrupting running Dispatches (compare ticket 13's rule that
  in-flight runs finish on the old revision).

Input from [Scoped tokens](22-scoped-tokens.md): retiring the legacy shared `A2M_TOKEN` is part of cutover.

## Grilling (operator, 2026-12-18) — all accepted

1. **Cut over one step at a time:** each porting step (proxy + scopes, live feed, jsonl reads, policy writes last) is
   its own small cutover with its own rollback. Retiring Node is a separate, final milestone.
2. **Go criteria per step:** contract suite green against Node and the Core; at least 7 days in **shadow** (the Core
   computes the same answers while Node still owns the file) with zero diffs; JEV assessment recorded as evidence
   (cutover is high impact, silence is not approval); **operator sign-off** in the shell, recorded.
3. **Rollback is one switch:** ownership per route group is a Core setting that applies without a restart. During
   a step's 14-day rollback window the Core writes only the existing file format (no new fields), so Node can always
   read it; format changes wait until Node is retired; agent2mind's `.bak` backups stay on.
4. **One writer per file:** the Core keeps an ownership file listing which side owns each state file; every Node
   writer (HTTP routes, MCP tools, supervisors, CLI) checks it and refuses a write it does not own, with an error
   pointing to the Core. This guard is the one Node change cutover needs.
5. **Drain before the switch:** a switch waits until running Dispatches touching that file finish (ticket 13's
   in-flight rule); new work queues meanwhile; after 30 minutes the switch is abandoned and retried later, never
   forced.
6. **Retiring Node** needs: every step owned by the Core and past its 14-day window without rollback; the MCP surface
   served by the Core; supervisors and CLI tools ported or retired; the Orca plugin pointed at the Core, which takes
   over port 7417; the legacy `A2M_TOKEN` retired. Node then stays installed but stopped for 30 days, then is removed.

## Resolution (2026-12-18)

Cutover is per step: shadow ≥ 7 days with zero diffs, contract suite green on both, JEV evidence, operator sign-off;
then a drained switch with a 14-day rollback window in which the Core keeps the existing file formats. An ownership
file makes every Node writer refuse files it no longer owns. Node retires on a checklist and stays stopped for 30
days before removal.

Follow-up: the A2A gateway's place in the porting order and retirement checklist is decided in [A2A gateway in open-agent2mind](28-a2a-gateway.md).
