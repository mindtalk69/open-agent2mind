# oa2m-api-message-tests — pin LiveMessage seq, defaults and tag handling

Lane: core (tests only). Worker: cline (`glm-5.3-flash` on sumopod; first run on the new model).
Timeout: 15m. Base: main + this brief.

Files: crates/a2m-api/tests/messages.rs

Tests only. Create the one new file above. Do not change any other file, especially nothing under
`crates/*/src/` or `crates/a2m-api/tests/fixtures/`.

## Why

`LiveMessage` in `crates/a2m-api/src/live.rs` (lines 187-288) is the live-feed message enum, tagged
by `"type"` in snake_case. `LiveMessage::seq()` is not tested for every variant, and the
`#[serde(default)]` fields of `ConnectionMessage` and `Patch` are only seen through full fixtures.

## What to write

New integration test file `crates/a2m-api/tests/messages.rs`, starting with `use a2m_api::*;` and
`use serde_json::json;` (copy the style of `crates/a2m-api/tests/live.rs` and
`crates/a2m-api/tests/connection.rs`). Build each message with `json!` and decode it with
`serde_json::from_value::<LiveMessage>`. Read field names and attributes from `live.rs`
(struct fields are camelCase on the wire, e.g. `bootId`, `lastSyncAt`); do not invent fields.
A `Connection` needs only `{"state": "connected"}`.

1. `seq_reads_patch_connection_and_heartbeat`: decode one `"type": "patch"` message with
   `seq` 7, one `"type": "connection"` with `seq` 8 and one `"type": "heartbeat"` with `seq` 9;
   assert `.seq()` returns 7, 8 and 9.
2. `a_connection_message_defaults_its_detail`: a `"type": "connection"` message without
   `detail` decodes to `LiveMessage::Connection(m)` with `m.detail == ""` and the `stale` value
   you sent read back.
3. `a_patch_without_lists_defaults_them_empty`: a `"type": "patch"` message without `tasks`,
   `removed`, `agents` and `coordination` decodes to `LiveMessage::Patch(p)` with all three lists
   empty and `p.coordination == None`.
4. `an_unknown_message_type_is_an_error`: `json!({"type": "bogus", "seq": 1})` fails to decode
   as `LiveMessage` (`is_err()`).

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 462 tests pass (458 + 4 new), clippy and fmt clean.
