# Task: oa2m-live L4a - longer JSON read timeout

Server routes can take 10-30 s cold (`/api/projects/audit` >15 s, `/api/assessments` ~32 s seen). `REQUEST_TIMEOUT` (10 s,
crates/a2m-client/src/lib.rs:41) is used for the connect timeout, every JSON GET (lib.rs:73) and the SSE handshake
(src/live.rs:226). JSON GETs time out before the server answers, so screens stay empty.

Files: crates/a2m-client/src/lib.rs, crates/a2m-client/src/live.rs, crates/a2m-client/tests/**
Capabilities: Rust. Impact: low.

## Change
- Keep `REQUEST_TIMEOUT` = 10 s for connect and the SSE handshake.
- Add `JSON_TIMEOUT: Duration = 45 s` used only by `Client::get` (lib.rs:73). A bounded value, not infinite.
- Add a loopback test (pattern: existing tests in crates/a2m-client/tests/sse.rs or src/live.rs tests) where a server delays
  a JSON response ~12 s... too slow for CI: make the timeouts overridable only under `#[cfg(test)]`/a pub(crate) field so the
  test uses e.g. 200 ms vs 1 s delay; assert a delayed-but-in-bound response succeeds and an over-bound one returns a timeout error.
- Do not change public API signatures or Error variants. No test deleted or weakened.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
