# oa2m-api-connection-tests — pin ConnectionState, Connection and LiveSource on the wire

Lane: core (tests only). Worker: goose (`gpt-5.6-terra`; reassigned after cline hit a missing Azure deployment).
Timeout: 15m. Base: main + this brief.

Files: crates/a2m-api/tests/connection.rs

Tests only. Create the one new file above. Do not change any other file, especially nothing under
`crates/*/src/`.

## Why

`ConnectionState`, `Connection` and `LiveSource` in `crates/a2m-api/src/live.rs` (lines 60-80 and
309-316) decode the feed's connection banner and build the `?source=` value. The fixture tests in
`crates/a2m-api/tests/live.rs` only see `connected` and `reconnecting`; `connecting`,
`disconnected`, the `Unknown` fallback, `Connection`'s defaults and `LiveSource`'s names are not pinned.

## What to write

New integration test file `crates/a2m-api/tests/connection.rs`, starting with `use a2m_api::*;`
and `use serde_json::json;` (copy the style of `crates/a2m-api/tests/live.rs`). Read names and
attributes from `crates/a2m-api/src/live.rs`; do not invent variants or fields.

1. `connection_states_use_snake_case_names`: for each pair
   `(Connecting, "connecting")`, `(Connected, "connected")`, `(Reconnecting, "reconnecting")`,
   `(Disconnected, "disconnected")`, assert `serde_json::to_value(state)` equals `json!(name)` and
   `serde_json::from_value::<ConnectionState>(json!(name))` equals the state.
2. `an_unrecognised_connection_state_is_unknown`: `json!("offline")` decodes to
   `ConnectionState::Unknown`.
3. `connection_defaults_detail_and_optional_times`: `json!({"state": "connecting"})` decodes to a
   `Connection` with `state == Connecting`, `detail == ""`, `at == None`, `since == None`.
   A second case with all four fields set (`"detail": "retry 1"`, `"at": "t1"`, `"since": "t0"`)
   reads each one back.
4. `live_source_names_are_lowercase_and_closed`: `LiveSource::Dispatch` serialises to
   `"dispatch"` and `LiveSource::Orca` to `"orca"`; both decode back; and
   `serde_json::from_value::<LiveSource>(json!("other")).is_err()` (LiveSource has no fallback).

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 458 tests pass (454 + 4 new), clippy and fmt clean.
