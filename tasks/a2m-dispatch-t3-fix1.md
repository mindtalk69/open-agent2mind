# Task: a2m-dispatch T3, fix review findings B1 and S1

Type: core

Your branch starts at codex's head 70a3885 plus this brief and the review. Keep that work.
Original task: `tasks/a2m-dispatch-t3.md`. Verdict file: `tasks/reviews/a2m-dispatch-t3-kilocode-review-2026-12-23-af70bd28c4c03da3.verdict.json`.

Files: crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/src/run.rs, crates/a2m-dispatch/tests/cli.rs

## Fix
1. **B1 (blocking):** a relative `AGENT_WT_ROOT` is resolved against the caller's directory for
   filesystem checks but against the main checkout for Git. The reference `cmd_list` and `cmd_clean`
   change to the main checkout first. Resolve every command's filesystem paths against the main
   checkout, and keep the paths shown to the user as the reference shows them.
2. **S1:** `run` must check the agent name and task file before looking for a Git repository, so the
   error messages match `crates/a2m-dispatch/reference/agent-dispatch.sh` outside a repository.

## Tests to add in `tests/cli.rs`
- `list` and `clean --force` with a relative `AGENT_WT_ROOT`, run from a repository subdirectory and
  from a linked worktree.
- Exact stderr for a missing task file and an unknown agent outside a repository.

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
`cargo` is in `~/.cargo/bin`; add it to PATH if needed, and `--offline` if there is no network.

## Constraints
No new dependency. Do not remove or skip tests. Tests use fake agents and temporary repositories only.
No push, merge, rebase or branch switch.
