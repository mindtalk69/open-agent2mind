# Task: independent review of the Rust recipe table and bash launcher (plan T1)

Type: review

Files: tasks/reviews/a2m-dispatch-t1-review-2026-12-22.verdict.json

## Goal
Review `git diff 7b6f9549aeb9f080246f5a05191a038759759239 d0a4c468966bd4c3affc762f1af7ac844e9acc08` (muse run that timed out, finished by codex). Brief:
`tasks/agent-codex-a2m-dispatch-t1.md` at the base commit. Behaviour reference:
`crates/a2m-dispatch/reference/agent-dispatch.sh` (`need`, `die`, `run_template`, `run_agent`, the `timeout -k 30s` call).

## Where to look hardest
1. Recipe parity: each of the 16 agents' argv, flag defaults versus appended flags, `</dev/null`, goose endpoint
   trim, agy through `script`, the template branch. Name any difference.
2. The prompt comes only from `.agent-prompt`, never in script text or argv of the shell; no env value in script or argv.
3. Script order: env.sh, `set -euo pipefail`, helpers, PROMPT, `a2m_agent_env`, recipe.
4. `LocalBash`: exit codes pass through, 124/137 on timeout, the watchdog cannot kill an unrelated process
   (PID reuse), log appended, stdin null.
5. Tests: do they test behaviour or restate the code? Every case named in the brief covered; isolated from the host env.
6. Scope: only the four allowed files; no test removed or skipped; no half-finished edits from the killed run.

## Known, do not report
- The muse timeout itself. The list has 16 agents, not 17 (plan miscount, corrected in the brief).

## Report format
`tasks/reviews/a2m-dispatch-t1-review-2026-12-22.verdict.json`: `reviewer`, `branch`, `base`, `head`,
`verdict` (accept | accept-with-should-fix | reject), `findings` (`id`, `severity` blocking | should-fix | nit,
`file`, `line`, `claim`, `evidence`), `checks_run`, `unverified`.

## How to verify
```bash
cargo test -p a2m-dispatch --test launch
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Add `--offline` if there is no network. Pin the review to head d0a4c468966bd4c3affc762f1af7ac844e9acc08.

## Constraints
No edits except the verdict file; no push, merge, rebase or branch switch.

## Time limit
You have 15 minutes. Run only the three checks under "How to verify"; do not run `cargo test --workspace`.
Write and commit-ready the verdict file as soon as those checks and your reading are done, before any deeper digging.
