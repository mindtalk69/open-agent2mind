# Cutover criteria and rollback

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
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
