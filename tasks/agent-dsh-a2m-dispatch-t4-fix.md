# Task: a2m-dispatch gate-push — fix review findings T4-R1 and T4-R2

Type: core

## Goal
Make the Rust gate's question-result line byte-compatible with the bash gate and pin it with tests.
Verdict file: `tasks/reviews/a2m-dispatch-t4-review-2026-12-22.verdict.json`.
Original brief: `tasks/agent-codex-a2m-dispatch-t4.md`. Reference: the final `jq` expression in
`crates/a2m-dispatch/reference/gate-push.sh`.

## Fix
1. T4-R1 (blocking), `src/gate/mod.rs`: `criteria` must list answers in the order the server sent them and
   print each `noul` as the server wrote it (`1` stays `1`, not `1.0`). `failed` lists names in that same
   order. `usage` keeps the server's key order, compact (no added whitespace), including nested objects.
   Thresholds still compare numerically.
   You may change `jev::ask` to return the raw body (`Result<String, String>`); `mod.rs` is its only caller.
   Keep `api_error` / `bad_response` behaviour. `serde_json` here has no `preserve_order` or `raw_value`
   feature and you must not change `Cargo.toml`: deserialize into your own order-preserving type
   (a serde `Visitor` collecting `Vec<(String, _)>`).
2. T4-R2, `tests/gate.rs`, add:
   - an exact-stdout test (only `ts` masked): two answers in reverse alphabetical order, one integer `noul`,
     `usage` with multiple keys in non-alphabetical order;
   - refused connection → `{"verdict":"error","reason":"api_error"}`, exit 2;
   - HTTP 500: the supplied key appears in neither stdout, stderr nor the log;
   - a multibyte UTF-8 character straddling the 60000-byte diff cap (`--payload` stays valid, diff ≤ 60000 bytes).

## How to verify
```bash
cargo test -p a2m-dispatch --test gate
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Add `--offline` if there is no network.

## Constraints
- Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/gate/jev.rs, crates/a2m-dispatch/tests/gate.rs
- No new dependencies or features; no `Cargo.toml` change. Do not remove or skip existing tests.
- No test calls the real JEV API.
