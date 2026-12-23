# Task: parity.sh must prove each case reached its intended state

Files: crates/a2m-dispatch/tests/parity.sh

## Goal
Fix finding R1 in `tasks/reviews/a2m-t04-parity-review.verdict.json`: `compare()` only checks bash == Rust, so two
equal wrong outcomes pass.

## Required
Before comparing the two sides, assert for EACH side and each run case its expected CLI exit, state, agent exit and
commit count, and required artifacts. At least: done; failed with exit=3; timeout with exit=124; setup-failed with
the agent not run; no-change with zero commits; done for background; the fake agent was invoked where applicable;
the injected cached-diff error actually fired. A missed expectation is a harness error: print it and exit nonzero.
Also compare `fake-argv` and `fake-argv.env` (finding N1) with temp paths masked.
Do not change source or reference files.

## How to verify
```bash
bash crates/a2m-dispatch/tests/parity.sh   # parity: 0 differences
# then prove the guard: on a temporary copy, make the failed and timeout fixtures succeed; it must exit nonzero.
```
