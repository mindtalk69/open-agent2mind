# oa2m-api-lifecycle-tests — pin the Lifecycle helpers and wire names

Lane: core (tests only). Worker: goose (`gpt-5.6-terra`; first task after lane re-verify).
Timeout: 15m. Base: main + this brief.

Files: crates/a2m-api/tests/lifecycle.rs

Tests only. Create the one new file above. Do not change any other file, especially nothing under
`crates/*/src/`.

## Why

`Lifecycle` in `crates/a2m-api/src/live.rs` (lines 13-59) mirrors `LIFECYCLE`, `TERMINAL` and
`REVIEW_STATES` in agent2mind's live-state.mjs. `rank()` orders the task list
(`crates/a2m-model/src/lib.rs:138`) and `is_review()` drives a filter in `app/src/state.rs:511`, but
no test pins either, and `is_terminal()` is not checked for every variant.

## What to write

New integration test file `crates/a2m-api/tests/lifecycle.rs`, starting with `use a2m_api::*;`
(copy the style of `crates/a2m-api/tests/live.rs`). Read the expected values from
`crates/a2m-api/src/live.rs`; do not invent variants.

Put all 15 variants in one `const ALL: [Lifecycle; 15]` at the top of the file, in declaration order.

1. `rank_orders_the_lifecycle`: assert the exact rank of every variant:
   Queued 1, VerifyingAssignment 2, Dispatching 3, Running 4; Waiting, Blocked, Verifying,
   AwaitingReview, AwaitingOrchestrator, AwaitingHuman, Cancelling 5; Unknown 8;
   Completed, Failed, Cancelled 9.
2. `terminal_states_are_exactly_completed_failed_cancelled`: for every variant in `ALL`,
   `is_terminal()` is true only for Completed, Failed and Cancelled; and every terminal variant has
   rank 9.
3. `review_states_are_exactly_the_three_awaiting_states`: for every variant in `ALL`, `is_review()`
   is true only for AwaitingReview, AwaitingOrchestrator and AwaitingHuman.
4. `wire_names_are_snake_case`: `serde_json::to_value` of VerifyingAssignment is
   `"verifying_assignment"`, of AwaitingOrchestrator is `"awaiting_orchestrator"`, of Queued is
   `"queued"`; and `serde_json::from_value::<Lifecycle>(json!("awaiting_human"))` is AwaitingHuman.
5. `an_unrecognised_state_is_unknown`: `serde_json::from_value::<Lifecycle>(json!("paused"))` is
   `Unknown`, which is neither terminal nor review.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 454 tests pass (449 + 5 new), clippy and fmt clean.
