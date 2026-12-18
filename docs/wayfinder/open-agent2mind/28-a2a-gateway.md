# A2A gateway in open-agent2mind

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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

More facts (2026-12-18): the gateway is running in production (`agent2mind-a2a` active). Context7 shows only the
Rust SDK's install line; its server API, and whether it can express our stricter rules, is unverified.

## Grilling (operator, 2026-12-18) — all accepted

1. **A fourth scope, `propose`**, below `operate`: create proposals, see and cancel only one's own tasks, only in the
   projects on the token's allowlist. A2A callers are ordinary host tokens in the one token store; the existing
   `a2a-callers.json` moves in when the gateway is ported.
2. **Only the orchestrator or the operator approves:** approve, reject and ask are limited to the orchestrator's
   session and the shell, never a worker's token. `operate` splits into **coordinator** and **worker** tokens.
3. **Keep now, port as its own step:** the Node gateway stays as a sidecar, then becomes its own cutover step after
   the jsonl reads and before policy writes, under the same rules (shadow, sign-off, drained switch, 14-day rollback).
   `a2a/*.jsonl` joins the ownership file; the gateway joins the Node retirement checklist; port 7318 is kept.
4. **SDK check first:** [Rust A2A SDK fit check](29-rust-a2a-sdk-check.md). If the SDK cannot express the contract,
   the Core implements the JSON-RPC itself, as Node does today.
5. **The existing contract is the bar:** agent2mind `docs/a2a-gateway.md` (state map, error codes, non-disclosure:
   no project list, workers, models or paths), checked by the black-box contract suite with non-disclosure tests.
6. **A Proposals tab in the shell** (variant D style): caller, project, time, status per row; caller text in a framed
   **untrusted caller text** box, plain text only; approve (opens a draft plan), reject with a reason, ask a question
   (the caller sees input required); a count badge when proposals wait.

## Resolution (2026-12-18)

A2A callers get the narrowest scope (`propose`), approvals stay with the orchestrator or the operator, the gateway is
ported as its own cutover step after an SDK fit check, the existing contract is the parity bar, and the shell gets a
Proposals tab that frames outside text as untrusted.
