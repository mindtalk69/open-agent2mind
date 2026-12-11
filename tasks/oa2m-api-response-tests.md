# oa2m-api-response-tests — decode tests for the untested response types

Lane: core (tests only). Worker: copilot (`mai-code-2`; first task after lane re-verify).
Timeout: 15m. Base: main + this brief.

Files: crates/a2m-api/tests/responses.rs

Tests only. Create the one new file above. Do not change any other file, especially nothing under
`crates/*/src/`.

## Why

`crates/a2m-api/src/routes.rs` defines the response types the app decodes. `PlanResponse`,
`PlanSummary`, `PlanTask`, `AssessmentsResponse`, `AssessmentSummary`, `Notice` and
`VersionResponse` are not referenced by any test. A wrong `rename_all`, a missing `#[serde(default)]`
or a lost `#[serde(flatten)]` would only show up against a live server.

## What to write

New integration test file `crates/a2m-api/tests/responses.rs`, starting with
`use a2m_api::*;` and `use serde_json::json;` (copy the style of `crates/a2m-api/tests/live.rs`).
Decode inline JSON with `serde_json::from_value(json!({...})).unwrap()`. No fixture files.
Read field names and attributes from `crates/a2m-api/src/routes.rs`; do not invent fields.

One `#[test]` each:

1. `plan_response_reads_camel_case_fields`: a `PlanResponse` whose `plan` has `id`, `revision: 3`,
   `state`, `stateLabel`, `tone`, `orchestratorLabel`, `hermesLabel`, and one task
   `{"id":"t1","state":"ready","agent":"codex","attempt":1,"dependsOn":["t0"]}`. Assert
   `state_label`, `orchestrator_label`, `hermes_label`, `revision`, and the task's `depends_on == ["t0"]`.
2. `plan_summary_defaults_and_keeps_unknown_keys`: a `PlanSummary` with only the required fields
   (`id`, `revision`, `state`, `stateLabel`, `tone`) plus an unknown key `"store": "file"`.
   Assert `tasks`, `blocking` and `advisory` are empty, `objective` is `None`, and
   `extra["store"] == "file"`.
3. `assessments_response_defaults_enabled_and_reads_summaries`: `{"ok":true,"assessments":[...]}`
   without `enabled`, one assessment with `id`, `taskId`, `state`, `updatedAt`, `requires:["capacity"]`
   and an unknown key `"run": 2`. Assert `enabled == false`, `task_id`, `updated_at`,
   `requires.len() == 1`, `stages` empty, and `extra["run"] == 2`.
4. `notices_response_defaults`: `{"ok":true}` decodes with `at == None`, `notices` empty,
   `unread == 0`.
5. `notice_defaults_dismissed_and_keeps_extra`: a `Notice` with `id`, `at`, `kind`, `severity` and an
   unknown key `"body": "x"`, no `dismissed`. Assert `dismissed == false`, `kind`, and
   `extra["body"] == "x"`.
6. `version_response_flattens_build_fields`: `{"ok":true,"label":"1.2.3","commit":"abc","builtAt":"t"}`.
   Assert `label`, `build["commit"] == "abc"`, `build["builtAt"] == "t"`, and that `build` does not
   contain `"ok"` or `"label"`.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```

Expected: 449 tests pass (443 + 6 new), clippy and fmt clean.
