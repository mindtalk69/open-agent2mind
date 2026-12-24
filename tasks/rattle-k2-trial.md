# Task: K2-trial, Rattle `scope` kernel first step (lane trial, 90 minutes)

Files: kernel/a2m-kernel/MODULE.bazel, kernel/a2m-kernel/BUILD.bazel, kernel/a2m-kernel/src/**, kernel/a2m-kernel/specs/**, kernel/a2m-kernel/proofs/**, kernel/a2m-kernel/tests/**, kernel/a2m-kernel/TRIAL-REPORT.md

## Goal
This is a lane trial: two lanes run the same task in separate worktrees, and the result decides which lane gets
capability `formal` and owns K2/K3. Build the first step of the Rattle kernel: the `A2MK1` input parser and the
`scope` decision, with **S1**, **S5** and **parser fail-closed** proved, passing the six cases below. An honest
report of what is still open scores better than a pass gained by weakening a contract.

## Context
- Spec (binding): `docs/superpowers/specs/2026-12-24-rattle-gate-kernel-design.md`: "Wire protocol" (`scope`),
  "Verdict", "Theorems: Scope" S1 and S5, "Also prove S/D-parse".
- Toolchain: Rattle at `3237c1496bb7566637d2bacf51c67d8c984d4e56`, path in `kernel/TOOLCHAIN.md` (from K0).
  Your module uses `local_path_override(module_name = "rattle", path = "<rattle checkout>/rattle")`.
- Skills to load: `rattle`, `antt`. A missing skill is a blocker: report it and stop.
- Reference behaviour: `crates/a2m-dispatch/src/gate/scope.rs` `offline_failures`; `src/gate/mod.rs` returns
  `no_files_list` before `offline_failures` when the claimed list is empty.

## Scope
- In scope: Bazel module; `#![targets("x86_64-linux")]`; netstring parser; scope decision; verdict printer;
  `main` (exit 0/1/2); a Bazel test running the six cases; `TRIAL-REPORT.md`.
- Out of scope — do NOT touch: anything outside `kernel/a2m-kernel/`; the `dispatch` subcommand (print
  `A2MK1 error unsupported`, exit 2); S2-S4 (do them only if S1, S5 and parse are done; they count as a bonus).

## The six cases
Facts are stdin bytes (`\n` is a newline). Each expected line ends with one newline.

| # | stdin | stdout | exit |
|---|---|---|---|
| 1 | `A2MK1 scope\nclaimed 2\n4:a.rs,\n4:b.rs,\nchanged 1\n4:a.rs,\ndeleted 0\nskip 0\n` | `A2MK1 accept` | 0 |
| 2 | `A2MK1 scope\nclaimed 1\n4:a.rs,\nchanged 2\n4:a.rs,\n4:c.rs,\ndeleted 0\nskip 0\n` | `A2MK1 escalate scope extra 1 4:c.rs,` | 1 |
| 3 | `A2MK1 scope\nclaimed 0\nchanged 1\n4:a.rs,\ndeleted 0\nskip 0\n` | `A2MK1 error no_files_list` | 2 |
| 4 | `A2MK1 scope\nclaimed 1\n4:a.rs,\nchanged 1\n4:a.rs,\ndeleted 1\n9:t_test.go,\nskip 1\n` | `A2MK1 escalate test_deleted,test_skipped extra 0` | 1 |
| 5 | `A2MK1 scope\nclaimed 1\n4:a.rs,\nchanged` (truncated) | `A2MK1 error protocol` | 2 |
| 6 | `A2MK1 scope\nclaimed 1\n3:x\ny,\nchanged 1\n3:x\ny,\ndeleted 0\nskip 0\n` | `A2MK1 accept` | 0 |

## Acceptance criteria (the trial rubric)
Pass needs all of 1-4:
- [ ] 1. `bazel build //...` in `kernel/a2m-kernel` exits 0 with no open goals.
- [ ] 2. `grep -rnE 'proved *= *False|unproved|axioms' kernel/a2m-kernel` finds nothing.
- [ ] 3. The public decision function's `ensures` state S1 and S5 as the spec words them, and the parser's
      `ensures` say: on any input it does not fully accept, the verdict is `error protocol`.
- [ ] 4. `bazel test //...` passes all six cases.
- [ ] `TRIAL-REPORT.md`: minutes used (`date` at start and end), number of `.dev` runs, each open goal left and
      why, any Rattle behaviour that surprised you, skills loaded.

Ranking between two passing lanes, in order: fewer review findings on the contracts; S2, S3, S4 proved; less time.

## How to verify
```bash
cd kernel/a2m-kernel && bazel build //... && bazel test //...
grep -rnE 'proved *= *False|unproved|axioms' kernel/a2m-kernel && echo FORBIDDEN || echo clean
```

## Constraints
- Hard limit 90 minutes. At 80 minutes stop, commit what you have, and write the report.
- No weakening a contract, strengthening a `requires`, or escape hatches. A failed trial with an honest report is
  a valid result.
- No network, file or environment access in Rattle code.
- Do not read or copy the other lane's branch.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=2 trial lanes: codex -> agent/codex/rattle-k2-trial, kilocode -> agent/kilocode/rattle-k2-trial; same base; timeout 90m; no merge (evidence only); reviewer codebuddy, separate session; depends=K0 -->
