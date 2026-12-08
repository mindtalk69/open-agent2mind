# Task: oa2m-live L1 fix - compile with futures-core

The orchestrator approves your question: add `futures-core = "0.3"` to app/Cargo.toml (already in Cargo.lock).
Your L1 commit is the base. app/src/state.rs:122 fails with E0599: bring `futures_core::stream::Stream` into
scope (and drop the comment about avoiding the dependency). Then make every L1 test actually pass.
Brief: tasks/oa2m-live-l1-connect.md still applies. Do not delete, skip or weaken tests.

Files: app/src/state.rs, app/src/main.rs, app/Cargo.toml, Cargo.lock, app/tests/live_connection.rs

## How to verify
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
