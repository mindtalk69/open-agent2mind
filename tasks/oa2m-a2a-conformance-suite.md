# Task: black-box A2A conformance test for the version header and error details

## Goal
One integration test file that checks the two A2A rules decided in wayfinder ticket 31 against any running A2A
gateway over HTTP. It runs against agent2mind's Node gateway today and against the Rust Core's gateway after the port
(ticket 28), so shadow mode has a parity bar for these rules. There is no Rust gateway yet, so this is the whole
"Core side" of ticket 31 that can be built now.

## Context
- Relevant files: `crates/a2m-api/tests/routes.rs` (style of the existing tests in this crate), `crates/a2m-api/Cargo.toml`
  (`serde_json` is already a dependency).
- Gateway contract (agent2mind repo, `docs/a2a-gateway.md` §1, §5): JSON-RPC 2.0 over `POST /rpc`. Node gateway
  default `http://127.0.0.1:7318`, no token needed from loopback.
- Skills to load: none.
- Facts the agent can't infer:
  - Rules under test: (1) `A2A-Version: 0.3` is always `-32009` `Version not supported`; a missing header is
    `-32009` only when the gateway runs with `A2M_A2A_REQUIRE_VERSION=on`, otherwise accepted (grace period).
    (2) The A2A-specific errors carry `error.data` = `[{ "@type": "type.googleapis.com/google.rpc.ErrorInfo",
    "reason": "<UPPER_SNAKE>", "domain": "a2a-protocol.org" }]` and **no** `metadata`; the standard JSON-RPC errors
    (-32600 to -32603, -32700) carry no `data`.
  - Reasons: -32001 `TASK_NOT_FOUND`, -32009 `VERSION_NOT_SUPPORTED`.
  - `GetTask` with `{ "tenant": "no-such-project", "id": "no-such-task" }` answers `-32001` (an unknown project
    and an unknown task look the same; non-disclosure).
  - The gateway's mode is told to the test by env, the test cannot discover it:
    `A2M_A2A_URL` (base URL; if unset, every test prints a skip line and passes) and
    `A2M_A2A_EXPECT_REQUIRE` (`on` or `off`, default `off`).
  - No HTTP client crate: use `std::net::TcpStream` with a hand-written HTTP/1.1 request (`Connection: close`,
    `Content-Length`), parse the body after the blank line, then `serde_json`. Plain `http://` loopback only.

## Scope
- In scope: create `crates/a2m-api/tests/a2a_conformance.rs` with tests for:
  1. `A2A-Version: 0.3` on `GetTask` → code -32009, message `Version not supported`, ErrorInfo reason `VERSION_NOT_SUPPORTED`.
  2. `A2A-Version: 1.0` on `GetTask` (unknown tenant/task) → code -32001, ErrorInfo reason `TASK_NOT_FOUND`, domain
     `a2a-protocol.org`, no `metadata` key.
  3. No `A2A-Version` header on the same call: with `A2M_A2A_EXPECT_REQUIRE=on` → -32009; with `off` → -32001.
  4. Invalid JSON body (`{`) → -32700 and no `data` field; unknown method (`NoSuchMethod`) → -32601 and no `data` field.
  5. The -32001 responses for two different unknown tenants are byte-identical apart from nothing (same body), to pin non-disclosure.
- Out of scope — do NOT touch: any file under `crates/*/src/`, `Cargo.toml` files, other tests, docs, agent2mind.

## Acceptance criteria
- [ ] With no `A2M_A2A_URL`, `cargo test -p a2m-api --test a2a_conformance` passes (all skip).
- [ ] Against the running Node gateway: `A2M_A2A_URL=http://127.0.0.1:7318 cargo test -p a2m-api --test a2a_conformance` passes (it runs with the switch off).
- [ ] Each assertion fails if the rule is broken: for each of tests 1 to 3, say in your report which line of the gateway response you changed in a scratch copy of the response to see it fail (no need to touch the gateway).
- [ ] `cargo test --workspace` and `cargo clippy -p a2m-api --tests` still pass.

## How to verify
```bash
cargo test -p a2m-api --test a2a_conformance
A2M_A2A_URL=http://127.0.0.1:7318 A2M_A2A_EXPECT_REQUIRE=off cargo test -p a2m-api --test a2a_conformance -- --nocapture
cargo test --workspace
```
If the sandbox cannot reach 127.0.0.1:7318, say so in the report and run only the first command; do not fake a pass.

## Constraints
- Files: crates/a2m-api/tests/a2a_conformance.rs
- No new dependencies and no changes to any `Cargo.toml`.
- Match the style of `crates/a2m-api/tests/routes.rs`; no unrelated edits.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end of your output.

<!-- Orchestrator only: agent=pi branch=agent/pi/oa2m-a2a-conformance-suite base=main -->
