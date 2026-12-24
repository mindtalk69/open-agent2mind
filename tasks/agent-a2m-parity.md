# Task: Bash vs Rust parity test for agent-dispatch and gate-push (T0-T4)

Files: crates/a2m-dispatch/tests/parity.sh

## Goal
One script that runs the reference bash scripts (`crates/a2m-dispatch/reference/*.sh`) and the Rust binaries
(`cargo build -p a2m-dispatch`) on identical throwaway repos and reports every behaviour difference.
This is step 1 of Task 6 in `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`.

## Cases
- agent-dispatch: init, run that ends done, failed, timeout, setup-failed, no-change, `--bg`, `--base`,
  `--no-setup`, list, log, clean, clean --force, help, and usage errors.
  Compare exit code, stdout, stderr, `.agent-status`, `.agent-task.md`, `info/exclude`, commit message and
  files in the commit. Mask only timestamps, pids and the two temp root paths.
- gate-push `--dry` (no network): in scope, out of scope, deleted test, added `.skip`, bad ref, missing brief.

## Rules
- Use a fake agent through `A2M_RUN_FAKE` (see `src/recipes.rs`, `tests/fixtures/fake-agent`).
  Isolate HOME, AGENT2MIND_STATE, AGENT_WT_ROOT and git config in temp directories. No network, no real agent.
- Do not change any source or reference file. A real difference is a finding, not something to hide or mask.
- Known deliberate difference: the Rust gate matches `xit(` only at a word start. Label it expected.
- Print `parity: N differences` with each one shown; exit 0 only when N is 0 (expected ones excluded).
- Finish within 10 minutes; commit early, then extend cases.

## How to verify
```bash
bash crates/a2m-dispatch/tests/parity.sh
```
A non-zero exit is acceptable when the differences are real; list them in your report.
