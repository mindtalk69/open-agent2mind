# Rust A2A SDK fit check

Type: `wayfinder:task` · Status: closed · Assignee: claude · Blocked by: —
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

## Result (2026-12-18)

Spike on branch `research/rust-a2a-sdk-check` (commit `0bd9ae4`, never merged): `research/rust-a2a-sdk-check/FINDINGS.md`.
SDK `a2a-lf` 0.4.4 + `a2a-server-lf` 0.6.1 on axum 0.8.

**Verdict: SDK with workarounds.** All seven items pass when the Core uses the SDK's `jsonrpc_router` with its own
`RequestHandler` (own JSONL store and semantics, not the SDK's default handler or in-memory store), its own Agent Card
route (the SDK's derives the ETag from `card.version` only, wrong for per-caller cards), and axum layers in front for
the Origin refusal, the bearer check and the 256 KiB limit (the SDK allows 10 MiB). Probed live: 403 on Origin, 401
without token, -32001 / -32602 for tenants, SUBMITTED on SendMessage, -32601, -32700, -32009, 413, -32004, -32003.

Two contract differences found:
- **Missing `A2A-Version` header:** the SDK, citing the A2A spec (§3.6.1/§3.6.2), reads an absent header as "0.3"
  and rejects it; agent2mind's gateway accepts it. A guard that inserts `1.0` keeps today's behaviour.
- **Error `data`:** SDK errors add a `data` array (`google.rpc.ErrorInfo`); the contract suite must allow or strip it.

## Checked against the A2A spec (Context7 `/websites/a2a-protocol`, 2026-12-18)

Both differences are agent2mind deviating from the spec; the SDK is correct:
- **§3.6.2 Server Responsibilities:** "Agents MUST interpret empty value as 0.3 version" and must return
  `VersionNotSupportedError` for an unsupported version. §3.6.1: clients MUST send `A2A-Version` (only 0.3 clients
  may omit it). agent2mind's gateway (`src/a2a-gateway.mjs` ~l.543) accepts an absent header as 1.0.
- **Error details (What's new in v1, item 7):** JSON-RPC errors MUST carry a `google.rpc.ErrorInfo` in `data` with
  `reason` (UPPER_SNAKE_CASE) and `domain: "a2a-protocol.org"`. agent2mind's gateway (~l.550) sends only
  `{ code, message }`.
