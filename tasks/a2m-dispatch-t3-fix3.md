# Task: a2m-dispatch T3, fix review finding on fix2 (backslash traversal)

Type: core

Your branch starts at your fix2 head f88ccd0 plus this brief and the review. Keep that work.
Verdict file: `tasks/reviews/a2m-dispatch-t3-fix2-review.verdict.json`.

Files: crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/tests/cli.rs

## Fix
`reject_dot_slug` only refuses three slugs. On Windows a backslash is a path separator (`..\.`), and a
drive path such as `C:\x` replaces the worktree root on join. Replace the character checks with Git's
own rule: in `clean` and `log`, before any filesystem or Git action, refuse the branch unless
`git check-ref-format refs/heads/<branch>` succeeds (run it with the existing `git` helper in the main
checkout; pass the name as an argument, never through a shell). Keep the error text
`invalid branch '<branch>'` and the comment saying this differs from the reference script. Keep the
existing usage error for an empty branch.

## Tests to add in `tests/cli.rs`
- `clean` and `log` refuse `..\.`, `C:\x` and `a/../b` and remove nothing (runs on unix).
- A normal branch with slashes is still cleaned (existing tests must keep passing).

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
`cargo` is in `~/.cargo/bin`; add it to PATH if needed, and `--offline` if there is no network.

## Constraints
No new dependency. Do not remove or skip tests. Tests use temporary repositories only.
No push, merge, rebase or branch switch.
