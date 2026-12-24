# Task: a2m-dispatch `gate-push` port (plan T4)

Type: core

## Goal
Port the bash pre-push gate `gate-push` to Rust inside `crates/a2m-dispatch`, with the same CLI, output
lines and exit codes, so it runs natively on Windows and Linux. This is Task 4 of
`docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`. It runs in parallel with Task 1 and shares no files.

## Context
- Read first: the plan's Global Constraints (gate defaults) and Task 4; the merged Task 0 code in
  `crates/a2m-dispatch/src/{env,layout,error}.rs` (`Env`, `state_dir`).
- Behaviour reference: `crates/a2m-dispatch/reference/gate-push.sh` (122 lines). Port it stage by stage:
  argument parsing, stage 1 offline checks, stage 2 question routing, `--dry` / `--payload`, stage 3 JEV call.
- Test style to follow: `crates/a2m-dispatch/tests/types.rs`.
- Skills to load: none.
- Facts the agent can't infer:
  - **Deliberate deviation from the reference:** the skip-detection pattern `xit\(` must match only at a
    word start (`\bxit\(` semantics), because the bash version flags every `exit(` call (it escalated Task 0
    for `std::process::exit(1)`). Apply the same word-start rule to `xdescribe\(`. Everything else matches the reference.
  - Key lookup order: `TYPESAFE_API_KEY` env; else the file `JEV_KEY_FILE` or `<state_dir>/jev/api-key`
    (strip `\r`, and trim the trailing newline). Log: `JEV_LOG` or `<state_dir>/jev/gate.jsonl`. Threshold
    `JEV_THRESHOLD` or `0.7`. URL `https://api.typesafe.ai/v1/systemone`, overridable by `JEV_URL` (new, for tests).
  - Run `git` as a subprocess (`git -C <repo> …`), as the reference does. Diff text for the model is
    `git diff -U3 <base> <head>` truncated to 60000 bytes (on a UTF-8 boundary).
  - Output is one JSON line on stdout. Key order must match the reference: error `{"verdict":"error","reason":…}`;
    escalate `{"verdict":"escalate","failed":…,"extra":…}` where `extra` is the extra files joined by single spaces
    with a trailing space (as `tr '\n' ' '` produces); dry `{"verdict":"dry-ok","mode":…,"asked":…,"files":[…]}`;
    accept/escalate after questions `{"verdict","failed","asked","mode","criteria","repo","base","head","usage","ts"}`
    (`usage` copied from the response, omitted if absent); offline accept
    `{"verdict":"accept","failed":"","asked":"none","mode":…,"criteria":{},"repo":…,"base":…,"head":…,"ts":…}`.
    `ts` is UTC `YYYY-MM-DDTHH:MM:SSZ`; `repo` is the repo top-level directory name. The crate's `serde_json` has no `preserve_order`,
    so its `Map` sorts keys: render each line with a small ordered writer (e.g. `Vec<(&str, Value)>` joined by hand), values escaped by `serde_json`.
  - Accept only when every asked answer's `noul` ≥ threshold. HTTP: `reqwest::blocking`, 60 s timeout,
    `Authorization: Bearer <key>`; any transport or non-2xx error → `{"verdict":"error","reason":"api_error"}` exit 2;
    unparsable answers → `bad_response`.
  - Append the result line to the log, creating the parent directory; if that fails, still print the line and keep the exit code.

## Scope
- In scope (exact interfaces, all `pub`):
  - `src/gate/mod.rs`: `pub mod scope; pub mod route; pub mod jev;` and `pub fn main(argv: Vec<String>) -> i32`.
  - `src/gate/scope.rs`: `pub fn claimed_files(brief: &str) -> BTreeSet<String>` (reference awk: a `Files:` line's
    inline list split on commas and trimmed; then following lines starting with `- ` until a line starting with
    neither a space nor `-`); `pub fn offline_failures(changed: &[String], claimed: &BTreeSet<String>, deleted: &[String], added_lines: &str) -> (Vec<&'static str>, Vec<String>)`
    returning (failed criteria in the order `scope`, `test_deleted`, `test_skipped`; extra files).
  - `src/gate/route.rs`: `pub struct Route { pub docs_only: bool, pub access: bool, pub tests: bool }`;
    `pub fn route(files: &[String], no_tests: bool, all: bool) -> Route` (reference stage 2, including the
    `--all` and docs-only overrides).
  - `src/gate/jev.rs`: `pub fn ask(url: &str, key: &str, payload: &serde_json::Value) -> Result<serde_json::Value, String>`.
  - `src/bin/gate-push.rs`: only `fn main() { std::process::exit(a2m_dispatch::gate::main(std::env::args().collect())) }`.
  - `tests/gate.rs`.
- Out of scope — do NOT touch: `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/{recipes,launch,wsl,run,cli}.rs`,
  `reference/`, `templates/`, other crates.

## Acceptance criteria
- [ ] `tests/gate.rs` passes (temp git repos; the mock JEV is a `std::net::TcpListener` on 127.0.0.1:0 in a thread
      answering one canned HTTP/1.1 response; `JEV_URL` points at it; tests pass env to the binary via
      `Command::env`, never by mutating the test process environment; binary path `env!("CARGO_BIN_EXE_gate-push")`):
  - `claimed_files_forms`: inline comma list; bullet list; both; empty `Files:`; list ends at the next `## ` heading.
  - `scope_escalates`: extra file → `{"verdict":"escalate","failed":"scope","extra":"b.rs "}` exit 1; deleted
    `foo.test.js` → `test_deleted`; added `it.skip(` line → `test_skipped`; all three → `scope,test_deleted,test_skipped`.
  - `exit_call_is_not_a_skip`: an added line `std::process::exit(1);` and `fn exit(` do **not** trigger `test_skipped`;
    an added `xit("x", …)` line does.
  - `errors_exit_2`: missing brief → `{"verdict":"error","reason":"no_brief: <path>"}`; unknown ref → `bad_ref: <ref>`;
    identical base/head → `empty_diff`; a question needed and no key anywhere → `no_api_key`.
  - `routing`: docs-only diff → accept, `mode:"docs-only"`, the mock receives no request; plain code → `offline-only`;
    `src/auth/x.ts` → asks `access`; `tests/x_test.rs` → asks `tests`; `--no-tests` and `--all` as the reference.
  - `dry_and_payload`: `--dry` prints `dry-ok` with the `files` array and exit 0; `--payload` prints
    `{"mode":…,"asked":…,"payload":{"model":"jev-latest","state":{"brief":…,"diff":…},"questions":{…}}}` with the diff capped at 60000 bytes.
  - `jev_threshold`: mock answers `{"answers":{"tests":{"noul":0.69}}}` → escalate `failed:"tests"`, exit 1;
    `0.7` → accept, exit 0; the line is appended to `JEV_LOG`; with `JEV_LOG` under an unwritable directory the
    line is still printed and the exit code unchanged.
  - `default_paths`: no `TYPESAFE_API_KEY`/`JEV_KEY_FILE`/`JEV_LOG`, `AGENT2MIND_STATE=<tmp>` holding `jev/api-key`
    (with `\r\n`) → key used (the mock checks the `Authorization` header) and the log lands in `<tmp>/jev/gate.jsonl`.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.

## How to verify
```bash
cargo test -p a2m-dispatch --test gate -- --nocapture
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
Crates are in the local cargo cache; add `--offline` if the sandbox has no network. The mock server binds
127.0.0.1 only; no test calls the real JEV API.

## Constraints
- Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/gate/scope.rs, crates/a2m-dispatch/src/gate/route.rs, crates/a2m-dispatch/src/gate/jev.rs, crates/a2m-dispatch/src/bin/gate-push.rs, crates/a2m-dispatch/tests/gate.rs
- No new dependencies; `reqwest` (blocking, json, rustls), `serde_json`, `chrono` are already declared. Do not add a regex crate: implement the skip patterns with plain string scanning.
- Never print or log the key; error reasons must not include it.
- Don't change the interface names or signatures above or Task 0's types; if one cannot work, stop and say why.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=codex branch=agent/codex/a2m-dispatch-t4 base=mindtalk69/agent-claude-vscode-plugin -->
