# Task: D3-fix - make the D3 branch green (fleet tests, clippy duplicate-mod)

Base: branch `agent/codex/oa2m-design-d3-state-run-3` (your D3 work, commit 460e237; it timed out at 60 minutes after committing).
Original brief: `tasks/agent-design-state.md`. Use `cargo test --workspace` and clippy as the check; do not touch the contract.

Two things fail on that branch:
1. `cargo test -p app --test fleet`: 3 tests fail because the fleet sample grew from 8 to 17 rows (left 17, right 8; sort-order test compares the
   old 8 agent names). My brief omitted `app/tests/fleet.rs` from Files; it is now allowed. Update the three tests to the new sample (17 rows, the new
   expected names/order) keeping each test's intent. Do not delete, weaken or `#[ignore]` any test, and do not shrink the sample back.
2. `cargo clippy --workspace --all-targets -- -D warnings` fails: "file is loaded as a module multiple times: `app/src/model.rs`"
   (clippy::duplicate_mod, in the `app` bin test target). Find which `mod`/`#[path]` pair loads it twice and fix the structure at the root.
   A narrowly scoped `#[allow(clippy::duplicate_mod, reason = "...")]` is acceptable only if every other test file in `app/tests` already
   shares source files by `#[path]` and removing the duplication is not possible; say which in your final note.

Files: app/tests/fleet.rs, app/tests/model.rs, app/tests/state.rs, app/src/main.rs, app/src/model.rs, app/src/state.rs, app/src/sample.rs
Capabilities: Rust, tests.

## How to verify
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
