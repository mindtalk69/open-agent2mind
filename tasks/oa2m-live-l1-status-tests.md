# Task: oa2m-live L1 - test the reconnecting status

Plan: docs/spec/live-connection-plan.md (r1).

Files: app/tests/live_connection.rs
Capabilities: tests, Rust. Impact: low (test code only).

## Change
Add one test to the existing file, using its `Server` harness and helpers: after the app is Live with a snapshot,
the event stream drops and cannot be re-opened. Assert that `AppState` reports `ConnectionStatus::Reconnecting`
with an attempt number of at least 1, and that the last good snapshot data is still present while it does.

## Rules
Test file only. If the test shows a real bug in app/src/state.rs or a crate, do not fix it: report it.
Do not delete, skip, ignore or weaken any existing test or assertion. No new dependencies. No fixed sleeps.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

## How to verify
```bash
cargo test -p app --test live_connection   # run 5 times
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
