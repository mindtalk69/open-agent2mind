# Task: oa2m-live L1 - make three connection tests reliable

Plan: docs/spec/live-connection-plan.md (r1). Findings: tasks/reviews/oa2m-live-l1-review.md (nonblocking items).

Files: app/tests/live_connection.rs
Capabilities: tests, Rust. Impact: low (test code only).

## Change
1. `sequence_gap_resyncs_and_duplicate_data_does_not_notify`: the event/notification counts are asserted as soon
   as the second stream request arrives, which depends on scheduling. Wait until all three have been observed,
   then assert exactly 3 of each.
2. `unreachable_is_offline_and_invalid_config_is_safe`: it releases a port and assumes nobody takes it. Use a
   loopback server that keeps the port and closes each connection instead.
3. Add one test: after `connect` replaces a feed, an update already queued by the old feed never changes the state.

## Rules
Test file only. If test 3 shows a real bug in app/src/state.rs, do not fix it: leave the test failing and report it.
Do not delete, skip, ignore or weaken any existing assertion. Do not build with debug info (disk space):
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

## How to verify
```bash
cargo test -p app --test live_connection   # run 5 times
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
