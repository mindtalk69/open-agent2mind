# Task: K3 Rattle kernel, `dispatch` subcommand, with proofs D0-D7

Files: kernel/a2m-kernel/src/**, kernel/a2m-kernel/specs/**, kernel/a2m-kernel/proofs/**, kernel/a2m-kernel/tests/**, kernel/README.md

## Goal
The `dispatch` subcommand of `a2m-kernel`: reads `A2MK1 dispatch` facts and prints `dispatch` or the first
`blocked <code>`, proved equal to a transcription of agent2mind's `dispatchGate` (D0) with D1-D7 proved, and in
agreement with every dispatch fixture from K1.

## Context
- Spec (binding): the design doc, "dispatch" protocol and "Theorems: Dispatch".
- Reference: agent2mind `src/plan.mjs` `dispatchGate` (ordered checks), `fileOverlap`, `dependsTransitively`,
  `reworkable`. Read it from an agent2mind checkout; do not change it.
- K2's module, parser and printer: reuse them.
- Skills to load: `rattle`, `antt`.

## Scope
- In scope: `gate_spec` in `specs/` as a line-by-line AnTT transcription of the ordered checks; the
  implementation; proofs D0-D7; fixtures test for `kernel/fixtures/dispatch/`.
- Out of scope — do NOT touch: the `scope` subcommand's contracts (K2), anything outside `kernel/`.

## Acceptance criteria
- [ ] `bazel build //...` exits 0, no open goals, no `proved = False` / `unproved` / `axioms`.
- [ ] `specs/` has a comment per check naming the `plan.mjs` line it transcribes; the reviewer checks each.
- [ ] D1-D7 are stated as `pub` lemmas about `gate_spec`, and D0 as the implementation's `ensures`.
- [ ] `dependsTransitively` is `#[total]` with an explicit measure, and a cyclic fixture terminates.
- [ ] Every dispatch fixture passes.

## How to verify
```bash
cd kernel/a2m-kernel && bazel build //... && bazel test //...
grep -rnE 'proved *= *False|unproved|axioms' kernel/a2m-kernel && exit 1 || true
```

## Constraints
- If `plan.mjs` and the spec disagree, stop and report; do not pick one.
- Same no-weakening rule as K2.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=1 (draft) agent=UNASSIGNED (needs capability formal) depends=K0,K1,K2 -->
