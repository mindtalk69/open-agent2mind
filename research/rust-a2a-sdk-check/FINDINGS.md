# Rust A2A SDK fit check (throwaway spike, never merged)

Ticket: docs/wayfinder/open-agent2mind/29-rust-a2a-sdk-check.md · Date: 2026-12-18
SDK: `a2a-lf` 0.4.4 (imported as `a2a`), `a2a-server-lf` 0.6.1 (imported as `a2a_server`), axum 0.8,
repo github.com/a2aproject/a2a-rs. Read from crate sources in ~/.cargo/registry; spike in `src/main.rs`.

Verdict: **SDK with workarounds.** Use `jsonrpc_router` with our own `RequestHandler` implementation
(not `DefaultRequestHandler` / `InMemoryTaskStore`), our own Agent Card route, and axum layers in front.

| # | Contract item | Result | How |
|---|---|---|---|
| 1 | JSON-RPC POST only at /rpc; card with ETag, 304 | pass (workaround) | `jsonrpc_router` nested at /rpc. SDK card router derives ETag from `card.version` only, wrong for per-caller cards; serve our own card route with our ETag and If-None-Match |
| 2 | tenant required; unreachable tenant -> -32001, no project list | pass | `tenant` field on every request type; our handler returns -32602 / -32001 |
| 3 | own bearer check; refuse Origin (403) | pass | axum middleware before the SDK: 403 on Origin, 401 without token (probed) |
| 4 | own JSONL task store with receipts | pass | implement `RequestHandler` ourselves; the SDK store is optional |
| 5 | SendMessage returns at once SUBMITTED; CancelTask records a request | pass | our handler decides (probed SUBMITTED) |
| 6 | error codes, 256 KiB limit | pass (workaround) | SDK maps -32601, -32700, -32009 itself; others from our handler (-32001, -32002, -32004, -32005). SDK body limit is 10 MiB; `RequestBodyLimitLayer(256 KiB)` in front gives 413 (probed) |
| 7 | streaming and push off | pass | our handler returns -32004 / -32003 |

Two differences from agent2mind's gateway to settle in the contract:
- **Missing `A2A-Version` header.** The SDK (citing spec §3.6.1/§3.6.2) treats an absent header as "0.3" and
  rejects it with -32009. agent2mind's contract accepts an absent header. The spike's guard inserts
  `A2A-Version: 1.0` when absent to keep today's behaviour; following the spec would reject such callers.
- **Error `data`.** SDK errors carry a `data` array with `google.rpc.ErrorInfo` (domain, reason, timestamp).
  The contract suite must say whether that extra field is allowed.
