# Task: Third independent review of a2m-dispatch T5 (cleanup scan control)

Files: tasks/reviews/a2m-t5-review3.verdict.json

## Goal
Review `git diff a2m-t5-fix2-base...HEAD -- crates/` against `tasks/agent-a2m-t5-fix2.md`. It must close the
second review's T5-R1: a failed process scan must never be reported as "all stopped". Do not edit
implementation files.

## Already decided by the coordinator (do not block on these)
See "Coordinator decisions on the second T5 review" in `docs/superpowers/plans/2026-12-22-rust-agent-dispatch.md`:
non-dumpable workers, unbounded setup/probe/env.sh waits, and PID reuse are accepted or deferred. If you have new
evidence that one of these decisions is wrong, give it as a nonblocking finding.

## Check especially
- Every accepted scan proves itself with the control; no path exits 0 without that.
- The control is killed and reaped on every exit path and is never signalled as a worker.
- Total script time stays under the 15s Windows-side bound in the worst case.
- Tests prove their claims and are not timing-fragile on a loaded CI machine.
- Regressions in the rest of `wsl.rs`.

## Deliverable
Write and commit: {"verdict":"accept"|"reject","blocking":[],"nonblocking":[],"checks":[],"unverified":[]}

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings
```
