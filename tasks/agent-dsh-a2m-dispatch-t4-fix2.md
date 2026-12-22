# Task: a2m-dispatch gate-push — fix review finding B1 (number spelling)

Type: core

## Goal
`criteria` and `usage` numbers must be printed exactly as the server wrote them (`0.50` stays `0.50`, `1` stays `1`),
as the bash gate does with jq. Today `OrderedVisitor` in `crates/a2m-dispatch/src/gate/mod.rs` goes through `f64`.
Verdict file: `tasks/reviews/a2m-dispatch-t4-fix-kilocode-review-2026-12-22-56c776b05d3503da.verdict.json`.

## Fix
- You may now add the `raw_value` feature to `serde_json` in `crates/a2m-dispatch/Cargo.toml` (this lifts the earlier
  ban for this one feature only; still no `preserve_order`, no `arbitrary_precision`, no new crate).
- Use `serde_json::value::RawValue` to keep number tokens verbatim; parse a number to `f64` only for the threshold
  comparison. Keep the server's key order and compact output (no added whitespace), including nested objects and arrays.
- Remove code that this makes unnecessary.
- `tests/gate.rs`: extend the exact-stdout test so an answer `noul` and a nested `usage` value are spelled `0.50`,
  with whitespace in the mock body that must not appear in the output.

## How to verify
```bash
cargo test -p a2m-dispatch --test gate
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Add `--offline` if there is no network.

## Constraints
- Files: crates/a2m-dispatch/Cargo.toml, crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/tests/gate.rs
- Do not remove or skip existing tests. No test calls the real JEV API.
