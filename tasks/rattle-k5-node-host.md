# Task: K5 agent2mind dispatchGate calls the Rattle kernel (off / shadow / enforce)

Repository: **mindtalk69/agent2mind** (this brief is kept in open-agent2mind; the work happens in an agent2mind
checkout on branch `agent/opencode/rattle-k5-node-host`).

Files: src/kernel.mjs, src/plan.mjs, test/kernel.test.mjs, test/fixtures/fake-kernel.mjs, AGENTS.md

## Goal
`dispatchGate` sends its facts to `$A2M_KERNEL` in `shadow` or `enforce` mode and combines verdicts as the
open-agent2mind spec says. With `off` (default) every existing plan test passes unchanged.

## Context
- Spec (binding): open-agent2mind `docs/superpowers/specs/2026-12-24-rattle-gate-kernel-design.md`, "dispatch"
  protocol, "Verdict", "Modes and combination".
- Encoder: copy-free reuse is not possible across repos, so port open-agent2mind
  `tools/kernel-fixtures/encode.mjs` (K1) into `src/kernel.mjs` and test it against K1's
  `kernel/fixtures/dispatch/*.facts` (read from `$OPEN_AGENT2MIND_DIR`, test skipped with a message if unset).
- Seam: the end of `dispatchGate` in `src/plan.mjs`, after the host verdict is known, before return. The gate is
  synchronous today: use `spawnSync` with `timeout: 2000` and `env: { PATH }`.
- State dir: `src/paths.mjs` `STATE_DIR`; records under `<state>/kernel/`.
- Skills to load: none.

## Scope
- In scope: `src/kernel.mjs` (encode, spawn, parse, combine, divergence log); a call from `dispatchGate`; a
  `blocked kernel-unavailable` result shape matching `blockedGate`; an `AGENTS.md` rule: "a change to
  `dispatchGate`'s checks needs a matching change to the Rattle kernel spec in open-agent2mind".
- Out of scope — do NOT touch: the order or meaning of existing checks in `dispatchGate`, `markDispatched`,
  the dashboard.

## Acceptance criteria
- [ ] `off`: `npm test` passes with no change to any existing test.
- [ ] Same fail-closed and disagreement matrix as K4, adapted to `blocked` results; `enforce` with a kernel that
      says `dispatch` while the host blocks returns the host's block unchanged.
- [ ] `duplicate: true` from either side is preserved (no second execution).
- [ ] `enforce` on a platform other than x86_64 Linux throws at server start, not at first dispatch.

## How to verify
```bash
npm test
node --test test/kernel.test.mjs
```

## Constraints
- No new dependencies.
- Do not change open-agent2mind from this task.

<!-- Orchestrator only: plan=rattle-gate-kernel rev=2 (draft) agent=opencode repo=agent2mind depends=K1 -->
