# Task: gate-push must not pass a check it could not run

Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/gate/scope.rs, crates/a2m-dispatch/tests/gate.rs, tasks/a2m-gate-fail-closed.md, tasks/ROUTING-LOG.md

## Goal
`gate-push` treated an unreadable input as an empty one, so the check that needed it passed. It must report an
error (exit 2) instead.

## Required
1. A brief that is not valid UTF-8 returns `bad_brief: not valid UTF-8`.
2. A failed deleted-files `git diff` returns `git_failed: list deleted files`.
3. A failed `git diff -U3` returns `git_failed: read diff`.
4. A brief with no usable file list returns `no_files_list: <brief>`; a `- Files:` bullet counts as a list when
   there is no `Files:` line. This reverses deliberate reference behaviour. The project coordinator chose it; the
   operator has not confirmed it, so it is a separate commit.
5. A moved file is checked at its old and new path, and a test moved to a non-test path counts as deleted. A test
   moved to another test path does not.
Each has a regression test that fails on the old code. These are deliberate deviations from
`reference/gate-push.sh`, which lets all five pass.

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
