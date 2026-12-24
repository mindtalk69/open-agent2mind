# Task: K2 Rattle kernel, `scope` subcommand, with proofs S1-S5

Files: kernel/a2m-kernel/MODULE.bazel, kernel/a2m-kernel/BUILD.bazel, kernel/a2m-kernel/src/**, kernel/a2m-kernel/specs/**, kernel/a2m-kernel/proofs/**, kernel/a2m-kernel/tests/**, kernel/README.md, kernel/TOOLCHAIN.md

## Goal
An `x86_64-linux` binary `a2m-kernel` whose `scope` subcommand reads `A2MK1 scope` facts on stdin and prints the
verdict, with S1-S5 and the parser property proved, and that agrees with every scope fixture from K1.

## Context
- Spec (binding): `docs/superpowers/specs/2026-12-24-rattle-gate-kernel-design.md`, "Wire protocol", "Verdict",
  "Theorems: Scope".
- Toolchain: `kernel/TOOLCHAIN.md` (written by the orchestrator after K0): Rattle commit, compiler path, host.
- Rattle docs: `rattle/docs/GUIDE.md` in the pinned Rattle checkout; reading order per the rattle skill.
- Skills to load: `rattle`, `antt` (from `anthropics/rattle/skills/`). A missing skill is a blocker to report.
- Reference behaviour: `crates/a2m-dispatch/src/gate/scope.rs` `offline_failures`; fixtures `kernel/fixtures/scope/`.

## Scope
- In scope: the Bazel module (`local_path_override` to the pinned Rattle checkout), `#![targets("x86_64-linux")]`,
  netstring parser, `scope` decision, verdict printer, `main` with exit codes 0/1/2, a Bazel test that runs every
  `kernel/fixtures/scope/*.facts` and compares stdout and exit code byte for byte.
- Out of scope — do NOT touch: anything outside `kernel/`; the `dispatch` subcommand (K3) beyond printing
  `A2MK1 error unsupported` with exit 2.

## Acceptance criteria
- [ ] `bazel build //...` exits 0 with no open goals.
- [ ] `grep -rnE 'proved *= *False|unproved|axioms' kernel/a2m-kernel` finds nothing.
- [ ] Contracts state S1, S2, S3, S4, S5 and parser totality/fail-closed as written in the spec, on the public
      decision function; the reviewer can read each `ensures` and map it to one theorem.
- [ ] Every scope fixture passes; a 100 000-path input finishes in under 1 s on the toolchain host.
- [ ] `kernel/README.md` says how to build, test, and what is trusted (host extraction, frontend, x86 model).

## How to verify
```bash
cd kernel/a2m-kernel && bazel build //... && bazel test //...
grep -rnE 'proved *= *False|unproved|axioms' kernel/a2m-kernel && exit 1 || true
```

## Constraints
- No weakening a contract or strengthening a `requires` to pass; report an open goal instead.
- Rattle code only for the decision; no network, files or environment access.
- Timebox: the first trial step (parser + S1 + S5) is 90 minutes; report progress at that point.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=1 (draft) agent=UNASSIGNED (needs capability formal) branch=agent/<lane>/rattle-k2-scope base=main -->
