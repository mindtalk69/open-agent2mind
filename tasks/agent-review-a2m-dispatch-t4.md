# Task: independent review of the Rust gate-push port (plan T4)

Type: review

Files: tasks/reviews/a2m-dispatch-t4-review-2026-12-22.verdict.json

## Goal
Review `git diff 7b6f9549aeb9f080246f5a05191a038759759239 f23abca309f2d024b061184b20ebaf826d4598ce`
(branch `agent/muse/a2m-dispatch-t4-r22ae85afeceb6f2e-run-2`, two muse runs that each hit the 15-minute
timeout after committing). Brief: `tasks/agent-codex-a2m-dispatch-t4.md` at the base commit. Behaviour
reference: `crates/a2m-dispatch/reference/gate-push.sh`. The port must keep the bash gate's CLI, JSON
output lines (key order included) and exit codes, with one deliberate change: `xit(` and `xdescribe(`
count as skips only at a word start.

## Where to look hardest
1. Parity with `reference/gate-push.sh` stage by stage: the `Files:` parser (inline comma list, then `- `
   bullets until a line starting with neither space nor `-`), deleted-test and added-skip patterns, the
   docs-only / access / tests routing including `--all` and `--no-tests`, `--dry` and `--payload` output,
   threshold comparison (`>=`), and every error reason string. Name any difference.
2. JSON lines: exact key order of each line shape listed in the brief's Facts; `extra` keeps the trailing space;
   `ts` UTC `YYYY-MM-DDTHH:MM:SSZ`; `usage` copied only when present. Is every value escaped through serde_json?
3. Secrets: the key must never reach stdout, stderr, the log or an error reason, including on HTTP errors.
4. Robustness: diff truncation at 60000 bytes on a UTF-8 boundary; key file with `\r\n`; unwritable log still
   prints and keeps the exit code; non-2xx and transport errors → `api_error` exit 2.
5. Tests: do they test behaviour or restate the implementation? The brief's named tests were split into
   finer ones (e.g. `missing_brief_exits_2`, `default_paths_use_state_dir`); confirm every brief case is covered.
6. The second run was killed mid-session: look for half-finished edits, dead code or TODOs.
7. Scope: only the six allowed files; no test removed or skipped.

## Known and accepted, do not report as findings
- The two timeouts themselves (muse does not exit after finishing).
- The word-start rule for `xit(` / `xdescribe(` is intentional.

## Report format
`tasks/reviews/a2m-dispatch-t4-review-2026-12-22.verdict.json`: `reviewer`, `branch`, `base`, `head`,
`verdict` (accept | accept-with-should-fix | reject), `findings` (each `id`, `severity` blocking | should-fix | nit,
`file`, `line`, `claim`, `evidence`), `checks_run` (real commands), `unverified`.

## How to verify
```bash
cargo test -p a2m-dispatch --test gate
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```
Add `--offline` if there is no network. Pin the review to head f23abca309f2d024b061184b20ebaf826d4598ce.

## Constraints
No edits except the verdict file; no push, merge, rebase or branch switch; no new dependencies.

<!-- Orchestrator only: agent=kilocode branch=agent/kilocode/review-a2m-dispatch-t4 base=agent/muse/a2m-dispatch-t4-r22ae85afeceb6f2e-run-2 -->
