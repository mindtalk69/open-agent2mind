# Task: Independent review of a2m-dispatch T5 (WSL launcher)

Files: tasks/reviews/a2m-t5-review.verdict.json

## Goal
Review `git diff faf2394...HEAD` against `tasks/agent-a2m-t5.md` and Task 5 plus Review Focus 4-5 in
`docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`. Do not edit implementation files.

## Check especially
- `cfg(windows)` code compiles by inspection (imports, unused items, types); nobody has compiled it yet.
- `wsl.exe` semantics: `--cd` and `--exec` order, quoting of a multi-line script holding `"` and `$`,
  `WSLENV=""`, GIT_DIR/GIT_WORK_TREE and line endings, setup scripts and `probe_script` through `Wsl`.
- `A2M_WSL_DISTRO` honoured everywhere; no secret or Windows state path crosses into WSL argv.
- Timeout: exit codes 124/137, and whether cleanup can kill the wrong process or miss the worker.
- `--bg` detach on Windows, and `log`/`list`/`clean` there. Unix behaviour unchanged.
- The later commits in the same range (tests/gate.rs, tests/types.rs before faf2394 are out of range): also read
  `git diff 5a30eec...faf2394 -- crates/a2m-dispatch/tests/gate.rs crates/a2m-dispatch/tests/types.rs crates/a2m-dispatch/src/cli.rs`,
  small Windows test fixes that have had no independent review.

## Deliverable
Write and commit: {"verdict":"accept"|"reject","blocking":[],"nonblocking":[],"checks":[],"unverified":[]}

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings
```
