# Task: independent review of the Rust foreground run lifecycle (plan T2)

Type: review

Files: tasks/reviews/a2m-dispatch-t2-review-2026-12-23.verdict.json

## Goal
Review `git diff fd9cc323574f3e4fb0d06d27bf250dc17c3e71fc 47a2519` (implemented by codex). Brief:
`tasks/a2m-dispatch-t2.md`. Behaviour reference: `crates/a2m-dispatch/reference/agent-dispatch.sh` (`cmd_run`,
`ensure_excludes`, `setup_deps`).

## Where to look hardest
1. Parity with `cmd_run`: validation order and exact messages, default base, status lines, log headers, prompt
   text, exit code to state, commit subject/body/identity, summary output. Name any difference.
2. Error paths after the worktree exists (launcher, git add, commit hook failure): what is left behind, and does
   `.agent-status` stay `running`? Compare with what the script leaves.
3. Lock: scope of the `fd-lock` guard; two parallel runs on one repo.
4. `setup_script` behaves like `setup_deps` under `set -euo pipefail`; no-timeout launch.
5. Tests: do they test behaviour; is every case in the brief covered; isolated from BASH_ENV and git config
   (review finding T1-R1); no `set_var`/`remove_var`; does a re-run child ever pass while running zero tests?
6. Scope: only the five allowed files; no test removed or skipped.

## Known, do not report
- The CLI, `--bg`, `list`, `log`, `clean`, `init` are a later task.

## Report format
`tasks/reviews/a2m-dispatch-t2-review-2026-12-23.verdict.json`: `reviewer`, `branch`, `base`, `head`,
`verdict` (accept | accept-with-should-fix | reject), `findings` (`id`, `severity` blocking | should-fix | nit,
`file`, `line`, `claim`, `evidence`), `checks_run`, `unverified`.

## How to verify
```bash
cargo test -p a2m-dispatch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Do not run `cargo test --workspace`. Do not set `CARGO_TARGET_DIR`.

## Constraints
No edits except the verdict file; no push, merge, rebase or branch switch.

## Time limit
15 minutes. Write the verdict file as soon as the checks and your reading are done, before any deeper digging.
