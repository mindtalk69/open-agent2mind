# Task: fix the Linux CI link failure

Files: .github/workflows/ci.yml
Capabilities: tests & CI, GitHub Actions. Impact: routine.

## Goal
The `linux` job is green again. In run 48045783949 its `cargo test --workspace` step failed with
`collect2: fatal error: ld terminated with signal 7 [Bus error]` while linking `app` test binaries.
The `windows` and `msrv` jobs passed. Last green run: commit 37a11b7.

## Context
Suspected cause (not confirmed): the runner runs out of disk while linking large debug test binaries.

## Scope
In the `linux` job only, reduce build disk use: set `CARGO_PROFILE_DEV_DEBUG: 0`,
`CARGO_PROFILE_TEST_DEBUG: 0` and `CARGO_INCREMENTAL: 0` as job `env`, and add a `df -h .` step
that runs with `if: always()` after the tests so the log shows the remaining space.
Out of scope: other jobs, Cargo.toml, source, tests.

## Rules
Do not remove, skip or weaken any step or test. No new third-party actions.

## How to verify
```bash
python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'
git diff --stat
```
The real proof is the CI run after merge; the orchestrator checks it.
