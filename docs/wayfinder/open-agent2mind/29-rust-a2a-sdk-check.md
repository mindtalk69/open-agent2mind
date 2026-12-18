# Rust A2A SDK fit check

Type: `wayfinder:task` · Status: open · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Can the official A2A Rust SDK (crates `a2a-lf`, `a2a-server-lf`, A2A v1.0; Context7 `/websites/a2a-protocol`) serve
agent2mind's gateway contract (agent2mind `docs/a2a-gateway.md`), or must the Core implement the JSON-RPC itself?
Decided in [A2A gateway in open-agent2mind](28-a2a-gateway.md). AFK: a throwaway spike on a `research/` branch,
never merged.

Build a minimal server with the SDK and check each item, recording pass / fail / workaround:

1. JSON-RPC 2.0 over HTTP POST only (`/rpc`), plus `GET /.well-known/agent-card.json` with `ETag` and `304`.
2. One `supportedInterfaces` entry per project with its own `tenant`; `params.tenant` required; an unreachable
   tenant answers `-32001` "task not found" without revealing which projects exist.
3. A hook before every request to run our own bearer-token check and refuse any request with an `Origin` header (403).
4. Our own task store (append-only JSONL with receipts for (caller, messageId) dedupe), not the SDK's in-memory one.
5. `SendMessage` always returns at once with `TASK_STATE_SUBMITTED`; `CancelTask` on an approved task only records a
   request.
6. Exact error codes (-32001, -32002, -32004, -32005, -32009, -32601, -32602, -32700) and the 256 KiB body limit.
7. Streaming and push notifications can be declared off.

Record the SDK version, the crate docs used, and the verdict: SDK, SDK with workarounds, or own JSON-RPC.
