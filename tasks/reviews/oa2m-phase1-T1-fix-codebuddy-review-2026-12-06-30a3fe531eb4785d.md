# Independent review: oa2m-phase1-T1-fix

Reviewed exactly `git diff f212ae2c8a5e0c0ef73c9dc54d45df27fbdca0c2 030fdf7ac6de8f62d08bd95925a23e06c6e5b07e`.

## Verdict

**accept.** W1-01 through W1-05 are addressed within the requested `a2m-client` scope. The new tests exercise each finding, no tests were removed or ignored, and all required local verification commands pass.

## Findings

No findings.

## Checks performed

- Confirmed the diff changes only `crates/a2m-client/Cargo.toml`, `crates/a2m-client/src/lib.rs`, and `crates/a2m-client/src/live.rs`; it does not change `a2m-api` or `a2m-model`, add a crate, or add a dependency.
- W1-01: verified that the shared reqwest client disables automatic redirects and that `redirects_return_an_error_without_a_second_request` checks both the 302 error and the absence of a follow-up request.
- W1-02: traced the 45-second SSE body-read idle deadline through timeout, session teardown, reconnect status, and backoff; `silent_stream_reconnects_after_idle_deadline` exercises the boundary at 44 and 45 seconds.
- W1-03: verified that response headers alone no longer reset the failure count, sessions without a decoded message increment it, and the third empty session enters polling; `three_empty_stream_sessions_fall_back_to_polling` covers the transition and poll request.
- W1-04: traced `ResyncHandle` through active SSE bodies, buffered events, reconnect backoff, poll intervals, and in-flight polls. A resync drops the session-owned cursor/parser/request state, starts with `Connecting`, clears stream and poll resume parameters, and preserves polling fallback where applicable. The four named resync tests cover these paths.
- W1-05: verified that `Cursor::observe` returns for heartbeats before changing either cursor field; the existing cursor test now includes an ID-bearing heartbeat.
- Compared test declarations in base and head: the client suite grows from 19 to 26 tests, with no test deleted, renamed out of existence, or marked ignored.
- `cargo test -p a2m-client`: passed, 26 tests, 0 failed, 0 ignored; test execution took 6.02 seconds (22.7 seconds wall time including compilation).
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo fmt --check`: passed.
- `cargo test --workspace`: passed, including 7 API integration tests, 26 client tests, 18 model tests, and doc-tests.

## Unverified areas

- No production agent2mind server, intermediary proxy, real packet loss, or workstation suspend/resume was exercised; those behaviors were assessed through loopback tests and control-flow inspection.
- No Windows build or CI run was performed locally.
- The resync API has no application consumer in this revision, so end-to-end wiring from a UI store's `ResyncNeeded` result to `ResyncHandle::resync` remains for the consuming task.
