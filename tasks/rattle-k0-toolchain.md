# Task: K0 build and pin the Rattle toolchain (operator, HITL)

Owner: operator. Not a worker task: it needs a host this fleet's cloud threads cannot reach.

## Goal
A built `rattle` compiler at a pinned commit on one x86-64 Linux host that the trial lanes (`codex`, `kilocode`)
can run Bazel on. Every Rattle task (K2-trial, K2, K3) is blocked until this is done.

## Host requirements (from anthropics/rattle `rattle/README.md`)
- x86-64 Linux, ≥12 cores, ≥32 GiB memory, ≥100 GB free disk; 4-6 hours for the bootstrap.
- rustup, Bash ≥4.4, GNU coreutils ≥8.31, network access during the build.
- Bazel 9.3.1 (from `rattle/.bazelversion`; use bazelisk).

## Steps
```bash
git clone https://github.com/anthropics/rattle /srv/rattle
git -C /srv/rattle checkout 3237c1496bb7566637d2bacf51c67d8c984d4e56   # pinned 2026-12-17
cd /srv/rattle/antt && rustup target add x86_64-unknown-linux-musl
cd /srv/rattle/rattle && ./bootstrap.sh            # may be silent for an hour
ls -l build/rattle
```
Smoke test, about a minute:
```bash
cd /srv/rattle/rattle/tests/programs/vec/vec && bazel build //... && echo SMOKE-OK
```
If that package path has moved, run `bazel build` on any one crate under `rattle/examples/` instead and note which.

## Report back to the orchestrator
- host name, `/srv/rattle` path (or yours), commit, `bazel --version`, wall time of the bootstrap
- smoke test output (last 20 lines)
- the Unix user the lanes run as, and that it can read `/srv/rattle` and write a Bazel cache
- where the Rattle and AnTT skills are installed for `codex` and `kilocode`
  (copy `/srv/rattle/skills/rattle` and `/srv/rattle/skills/antt` into each agent's skills folder)

The orchestrator writes these into `kernel/TOOLCHAIN.md`. Do not share Bazel or AnTT caches with untrusted jobs
(Rattle's security notes).
