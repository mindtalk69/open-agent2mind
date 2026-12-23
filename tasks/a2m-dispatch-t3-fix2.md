# Task: a2m-dispatch T3, fix review finding C1

Type: core

Your branch starts at your fix1 head 65fa909 plus this brief and the review. Keep that work.
Verdict file: `tasks/reviews/a2m-dispatch-t3-fix1-review.verdict.json`.

Files: crates/a2m-dispatch/src/cli.rs, crates/a2m-dispatch/tests/cli.rs

## Fix
**C1 (blocking):** `clean` accepts the branch `..` (and `.`). The slug is then the parent of the
worktree root (or the root itself), so `clean .. --force` can remove a linked worktree outside
`AGENT_WT_ROOT`. Refuse a branch whose slug is empty, `.` or `..` before any filesystem or Git
action, in `clean` and in `log`. Git does not allow these as branch names, so no valid use is lost.
The reference shell script has the same hole; this refusal is an intentional difference. Say so in a
one-line comment.

## Tests to add in `tests/cli.rs`
- `clean .. --force` with the worktree root nested inside a linked worktree: non-zero exit, and that
  worktree and its files still exist.
- `clean .` and `clean ''` are refused and remove nothing.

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
