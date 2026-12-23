# Task: Independent review of the a2m-dispatch T0-T4 parity work

Files: tasks/reviews/a2m-t04-parity-review.verdict.json

## Goal
Review `git diff 5a30eec...HEAD` (parity.sh plus the fixes; briefs: tasks/agent-a2m-parity.md, tasks/agent-a2m-t04-fix.md).
Do not edit implementation files. Check especially that parity.sh cannot pass vacuously or hide a real difference in
its "expected" labels, that both sides really run different implementations, and that the R3/R5 changes match
`crates/a2m-dispatch/reference/agent-dispatch.sh`. Note any run state or command the comparison does not cover.

## Deliverable
Write and commit: {"verdict":"accept"|"reject","blocking":[],"nonblocking":[],"checks":[],"unverified":[]}

## How to verify
```bash
cargo test -p a2m-dispatch && bash crates/a2m-dispatch/tests/parity.sh
```
