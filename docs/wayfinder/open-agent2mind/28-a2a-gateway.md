# A2A gateway in open-agent2mind

Type: `wayfinder:grilling` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

How does agent2mind's A2A gateway (external agents proposing work over the A2A 1.0 protocol) fit
open-agent2mind's scopes, cutover and shell UI?

Facts (2026-12-18):
- agent2mind runs the gateway as a **separate Node process** (`bin/a2a-gateway.mjs`, user unit
  `agent2mind-a2a`, off unless `A2M_A2A_GATEWAY=on`), JSON-RPC 2.0 on `127.0.0.1:7318`, contract in
  agent2mind `docs/a2a-gateway.md`. Methods: SendMessage, GetTask, ListTasks, CancelTask, plus the Agent
  Card. Callers only **propose**: every task waits for orchestrator approval, and worker, model and lane
  are never exposed. It writes `$AGENT2MIND_STATE/a2a/receipts.jsonl` and `proposals.jsonl`.
- Caller auth (`src/a2a-auth.mjs`) is the pattern [Scoped tokens](22-scoped-tokens.md) adopted: per-caller
  tokens stored as SHA-256 hashes, each with a project allowlist.
- An **official A2A Rust SDK** implements A2A v1.0: crates `a2a-lf` and `a2a-server-lf` (Context7
  `/websites/a2a-protocol`, a2a-protocol.org). Official SDKs also exist for Python, JS, Java and Go.

Decide:
- **Scope:** a fourth scope `propose` below `operate` (create proposals, see only one's own tasks, within a
  project allowlist), or A2A callers as a separate token kind.
- **Port or keep:** port the gateway into the Core on the Rust SDK, or keep the Node process as a sidecar
  until Node retires; where it sits in the porting order, the ownership file and the Node retirement
  checklist of [Cutover criteria and rollback](16-cutover-criteria.md).
- **Shell inbox:** how proposals appear in the Tauri shell in the variant D style: caller text framed as
  untrusted, approve / reject / ask, and how an approved proposal hands over to planning.
- **Contract parity:** whether the existing `docs/a2a-gateway.md` is the contract the Core must match
  (state map, error codes, what is never disclosed), checked by the same black-box contract suite.
