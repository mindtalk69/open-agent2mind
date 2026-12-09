# Task: oa2m-live L4b - Summary.merged_today and reassigned become Option

The server does not send these (docs/spec/live-data-gaps.md, Dashboard). docs/spec/app-state-interface.md A1: fields the
server does not send are `Option` and render as an em dash.

Files: app/src/model.rs, app/src/state.rs, app/src/views/dashboard.rs, app/samples/**, app/tests/dashboard.rs, app/tests/state.rs, app/tests/live_connection.rs
Capabilities: Rust, tests. Impact: low.

## Change
- `Summary.merged_today` and `Summary.reassigned`: `u32` -> `Option<u32>` (model.rs:145,147). Sample JSON keeps its values (still `Some`).
- dashboard.rs:217,219: render `None` as an em dash using the existing `value_or_dash` pattern; `Some(n)` unchanged.
- Live mode (state.rs): these are `None`. Samples/disconnected state unchanged.
- Update tests that reference them (tests/dashboard.rs:73, tests/state.rs:192) and add one assertion that a live-built Summary renders "—" for both.
- `OrchestratorProfile.role_check` and `Notice.body` stay `String`: an empty string already renders "—". Do not touch.
- No test deleted or weakened.

## How to verify
```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
