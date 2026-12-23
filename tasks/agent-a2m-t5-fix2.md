# Task: a2m-dispatch T5 - the WSL cleanup must prove its process scan works

Files: crates/a2m-dispatch/src/wsl.rs

## Problem
In `CLEANUP_SCRIPT`, `match` hides scanner errors: if `grep` fails (missing option, broken /proc), the scan is
empty and cleanup exits 0, "all stopped". grep's exit status alone cannot be used: it is always 2 because other
users' `/proc/<pid>/environ` files are unreadable.

## Required: a positive control
- The script starts its own control process carrying the tag (`env A2M_RUN_ID=$token sleep 60 &`), and waits a
  bounded time (about 2s) until the scan finds it. If it never does, exit 1.
- Every later scan, including the final one, counts only if it also finds the control. Otherwise exit 1.
- The control is never reported as a worker and never signalled with them; it is killed and reaped on every exit
  path, so no tagged process remains afterwards.
- If nothing but the control is tagged, exit 0 quickly.
- Comment (one or two lines): a same-user process that made itself non-dumpable has an unreadable environ and
  is not detected. This is an accepted limit; do not fail on unreadable processes (ssh-agent and gpg-agent are
  normally unreadable, so that would break every cleanup).

## Tests (Linux)
- With a `grep` that exits 2 and prints nothing first on PATH: cleanup exits nonzero and the tagged worker is
  still alive (check with its `Child` handle, not with the scanner).
- With a `grep` that works for the first scans and then fails: nonzero.
- Existing cleanup tests still pass. In `cleanup_script_kills_tagged_leaves_bystanders`, check that the
  workers stopped through their `Child` handles as well as with the scanner, and run the script with a deadline
  instead of an unbounded `status()`.

## Limits
Only `wsl.rs`, no new dependency, no change to launch, distribution or timeout behaviour.

## How to verify
```bash
cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings && cargo fmt -p a2m-dispatch --check
```
