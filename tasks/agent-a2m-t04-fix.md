# Task: Close the bash/Rust differences in a2m-dispatch T0-T4

Files: crates/a2m-dispatch/src/gate/mod.rs, crates/a2m-dispatch/src/gate/scope.rs, crates/a2m-dispatch/src/run.rs, crates/a2m-dispatch/tests/gate.rs, crates/a2m-dispatch/tests/run.rs, crates/a2m-dispatch/tests/parity.sh

## Required
1. Bug: for an out-of-scope file the Rust gate prints `"extra":"change.rs "`; `reference/gate-push.sh` prints
   `"extra":"change.rs"`. Match bash for one and for several extra files.
2. T2 R3 (`run.rs`): the reference runs `setup_deps` as an `if !` condition, so `set -e` is off inside it. Match.
3. T2 R5 (`run.rs`): any nonzero `git diff --cached --quiet` means "has changes" in the reference. Match.
4. `parity.sh`: add cases for 2 and 3, and label these as expected differences (keep them shown, excluded from the
   count): the extra `.agent-prompt` entry in info/exclude (the Rust port needs it), and the two PATH preamble
   lines that only the bash help prints.
Do not change reference files. Add a test for each of 1-3.

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings && cargo fmt -p a2m-dispatch --check
bash crates/a2m-dispatch/tests/parity.sh   # must print: parity: 0 differences
```
