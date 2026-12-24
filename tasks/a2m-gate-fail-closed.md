# Task: gate-push must not pass a check it could not run

Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/tests/gate.rs, tasks/a2m-gate-fail-closed.md, tasks/ROUTING-LOG.md

## Goal
`gate-push` treated an unreadable input as an empty one, so the check that needed it passed. It must report an
error (exit 2) instead.

## Required
1. A brief that is not valid UTF-8 returns `bad_brief: not valid UTF-8`.
2. A failed deleted-files `git diff` returns `git_failed: list deleted files`.
3. A failed `git diff -U3` returns `git_failed: read diff`.
Each has a regression test that fails on the old code. These are deliberate deviations from
`reference/gate-push.sh`, which ignores the same failures.

## Out of scope
A brief with no recognised `Files:` list still skips the scope check. The reference and
`offline_failures_order_and_extra` do this on purpose; changing it is the operator's decision.

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy -p a2m-dispatch --all-targets -- -D warnings
cargo fmt --check
bash crates/a2m-dispatch/tests/parity.sh
```

## Assignment
Implemented directly by Claude in a cloud thread at the operator's request, instead of through Hermes. Hermes and
JEV are not reachable from there, so JEV: unavailable. Independent review: pending.
