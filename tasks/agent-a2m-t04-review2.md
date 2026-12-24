# Task: Re-review parity.sh after the anti-vacuity fix

Files: tasks/reviews/a2m-t04-parity-review2.verdict.json

## Goal
Review `git diff a2m-t04-fix2-base...HEAD` against finding R1/N1 in `tasks/reviews/a2m-t04-parity-review.verdict.json`
and `tasks/agent-a2m-t04-fix2.md`. Confirm every run case asserts its intended state on both sides and that broken
fixtures now fail. Do not edit implementation files.

## Deliverable
Write and commit: {"verdict":"accept"|"reject","blocking":[],"nonblocking":[],"checks":[],"unverified":[]}

## How to verify
```bash
bash crates/a2m-dispatch/tests/parity.sh
```
