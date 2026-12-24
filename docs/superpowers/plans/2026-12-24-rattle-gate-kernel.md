# Rattle gate kernel: implementation plan

> In this project every task runs through the fleet: the orchestrator writes `tasks/<branch>.md` from the task
> below and submits it to Hermes; a separate reviewer task gates each one.

**Plan id:** `rattle-gate-kernel` · **revision:** 2 · **state:** `draft` (not submitted to Hermes; not authorized)

**r2 (2026-12-24):** the operator chose option 1 for the `formal` capability: a bounded lane trial between `codex`
and `kilocode` (task K2-trial). K2/K3 go to the winner. Added K0 and K2-trial briefs.

**Goal:** a Rattle program, `a2m-kernel`, that makes the push-gate and dispatch-gate decisions with proved safety
properties, called by the existing Rust `gate-push` and the Node `dispatchGate`. It runs in shadow mode first and
can only make a decision stricter.

**Spec:** [`docs/superpowers/specs/2026-12-24-rattle-gate-kernel-design.md`](../specs/2026-12-24-rattle-gate-kernel-design.md).
The protocol, theorems, modes and fixture rules there are binding on every task here.

**Repositories:** `open-agent2mind` (this repo: kernel, fixtures, Rust host) and `agent2mind` (Node host, K5). The
K5 brief lives here and is applied by a worker in an agent2mind checkout.

**Tech stack:** Rattle (pinned commit, K0), Bazel, AnTT; Rust 2024 (`a2m-dispatch`); Node (agent2mind).

## Evidence used for this plan (2026-12-24)

- `anthropics/rattle` README and `skills/rattle/SKILL.md`: research preview; `x86_64-linux` only; Bazel module with
  `rattle_library`; bootstrap 4-6 h on 12 cores / 32 GiB; no tags or release binaries.
- `docs/agents/fleet.json` (updated 2026-12-13): 15 enabled, ready, dispatchable lanes; capabilities declared are
  `core`, `ui`, `tail`, `tests`, `api`, `review`. **No lane declares a formal-verification capability.**
- `crates/a2m-dispatch/src/gate/scope.rs` (`offline_failures`, `claimed_files`) and agent2mind `src/plan.mjs`
  (`dispatchGate`, `fileOverlap`, `dependsTransitively`) are the behaviour references.
- This plan was prepared in a cloud thread: Hermes MCP, JEV, Artificial Analysis and modelgrep were **not
  available**. The cloud container (4 cores, 15 GiB) cannot bootstrap Rattle.

## Task DAG

```mermaid
flowchart LR
  K0[K0 toolchain - operator] --> KT[K2-trial codex + kilocode]
  KT --> K2[K2 scope kernel]
  K1[K1 fixtures + encoder] --> K2
  K2 --> K3[K3 dispatch kernel]
  K1 --> K3
  K1 --> K4[K4 gate-push host]
  K1 --> K5[K5 Node host - agent2mind]
  K2 --> K6[K6 shadow rollout]
  K3 --> K6
  K4 --> K6
  K5 --> K6
```

Each of K1-K5 has a review task (`review-K<n>`, separate session, review lane) before merge. K1 can start now; it
needs no Rattle toolchain. K4 and K5 build against a **fake kernel** that replays the K1 corpus, so they do not
wait for K2/K3.

## New capability: `formal`

K2 and K3 need Rattle/AnTT proof work. No lane in `fleet.json` declares it, so under the lane rules they are
**not dispatchable** and stay with the orchestrator until the operator decides one of (r2: **option 1 chosen**):

1. **(Recommended)** Add capability `formal` to one high-class lane after a bounded trial: the trial is K2's first
   step only (the `scope` crate with S1 and S5 proved), 90 minutes, on the toolchain host. Candidates by current
   evidence: `codex` (gpt-6.1-sol, most `core` history) and `kilocode` (gpt-6-astra, `core`+`review`). Give the
   lane the Rattle and AnTT skills from `anthropics/rattle/skills/`. The lane that passes owns K2/K3; the other
   reviews.
2. The orchestrator implements K2/K3 under the direct-implementation exception (reason: no eligible worker has the
   capability). Limits would exceed `maxDirectExecutionMinutes: 30`, so this also needs the operator.
3. Stop after K1, K4, K5 (hosts with `off`/`shadow` against the fake kernel) and revisit when Rattle has releases.

## Tasks

### K0: Rattle toolchain on the server (operator, HITL)

Bootstrap `anthropics/rattle` at a pinned commit on a Linux x86-64 host with ≥12 cores and ≥32 GiB (mlk-server or
a build box), and record: commit, `build/rattle` path, Bazel version, `bazel run` of `rattle/examples` smoke test
result. The orchestrator writes these into `kernel/TOOLCHAIN.md`. Workers get read access to the toolchain on that
host. No secret is involved.

Brief: [`tasks/rattle-k0-toolchain.md`](../../../tasks/rattle-k0-toolchain.md). Pinned Rattle commit
`3237c1496bb7566637d2bacf51c67d8c984d4e56` (2026-12-17), Bazel 9.3.1.

### K2-trial: lane trial for capability `formal` (`codex` and `kilocode`, in parallel)

Brief: [`tasks/rattle-k2-trial.md`](../../../tasks/rattle-k2-trial.md). Both lanes get the same brief on separate
branches from the same base, 90 minutes each. Trial branches are evidence and are not merged.

After both finish, `codebuddy` (not a candidate) reviews both branches in one separate session against the rubric
in the brief, then the orchestrator decides:

- one lane passes, or both pass: the higher-ranked lane gets `formal` and owns K2/K3, starting from its own trial
  branch; the other lane reviews K2/K3.
- neither passes: return to the operator with both reports (options 2 or 3).

Record the result by adding `formal` to the winner's `capabilities` in agent2mind's fleet for this project, then
re-verify the lane with `node src/cli.mjs lane open-agent2mind --lane "<lane>" --agent <id> --reverify`, and log
both runs in `tasks/ROUTING-LOG.md`.

### K1: fixture corpus and `A2MK1` encoder (`tests`)

Brief: [`tasks/rattle-k1-fixtures.md`](../../../tasks/rattle-k1-fixtures.md).

### K2: `scope` kernel in Rattle (`formal` + `core`)

Brief: [`tasks/rattle-k2-scope-kernel.md`](../../../tasks/rattle-k2-scope-kernel.md).

### K3: `dispatch` kernel in Rattle (`formal` + `core`)

Brief: [`tasks/rattle-k3-dispatch-kernel.md`](../../../tasks/rattle-k3-dispatch-kernel.md).

### K4: `gate-push` host integration (`core`)

Brief: [`tasks/rattle-k4-gate-host.md`](../../../tasks/rattle-k4-gate-host.md).

### K5: agent2mind `dispatchGate` host integration (`api`, agent2mind repo)

Brief: [`tasks/rattle-k5-node-host.md`](../../../tasks/rattle-k5-node-host.md).

### K6: shadow rollout (orchestrator + operator)

Install the K2/K3 binary on the server, set `A2M_KERNEL_MODE=shadow` for both hosts, and watch
`<state>/kernel/divergence.jsonl`. Each divergence becomes a fixture and a bug in whichever of the three
implementations is wrong. `enforce` only on the operator's decision, per the spec's promotion rule.

## Handoff records

```text
task:        K1 fixtures + encoder
plan:        rattle-gate-kernel
plan-rev:    2 (draft, not authorized)
difficulty:  moderate
impact:      moderate: a wrong expected verdict would be caught by three implementations disagreeing
model:       standard
worker:      pi / azure-malky-misqeot6-eastus2/gpt-6.3-astra (lane tests & CI, capabilities core+tests, verified 2026-12-18)
reviewer:    kilocode / azure-malky-misqeot6-eastus2/gpt-6-astra (review), separate session
files:       see tasks/rattle-k1-fixtures.md
verify:      node --test tools/kernel-fixtures/*.test.mjs && cargo test -p a2m-dispatch --test kernel_fixtures
depends on:  none; review-K1
delegation:  delegate (pending Hermes)
JEV:         unavailable (cloud thread, no JEV tool); moderate impact, proceeds with the gap recorded
assessment:  none yet; Hermes to obtain at dispatch
recovery:    none
Hermes:      unavailable in this thread; lanes read from docs/agents/fleet.json
external:    unavailable
skills:      superpowers:writing-plans pattern followed manually; not invoked
review:      standard depth; base = plan authorization commit
```

```text
task:        K2-trial (two runs)
plan:        rattle-gate-kernel
plan-rev:    2 (draft, not authorized)
difficulty:  difficult (new language, proofs)
impact:      low: evidence only, branches are not merged
model:       high
worker:      codex / gpt-6.1-sol (core, verified 2026-12-18) and kilocode / azure-malky-misqeot6-eastus2/gpt-6-astra (core+review+tests, verified 2026-12-18)
reviewer:    codebuddy / kimi-k3.1-pro (review), separate session, both branches
files:       kernel/a2m-kernel/** (see tasks/rattle-k2-trial.md)
verify:      cd kernel/a2m-kernel && bazel build //... && bazel test //...
depends on:  K0; review-K2-trial
delegation:  delegate (operator decision 2026-12-24, plan r2); blocked until K0 reports a toolchain host
JEV:         unavailable in this thread; low impact, proceeds with the gap recorded
assessment:  none; Hermes to obtain at dispatch
recovery:    none
Hermes:      unavailable in this thread
external:    unavailable
skills:      rattle, antt (installed by the operator in K0)
review:      rubric in the brief; contracts read against the spec
```

```text
task:        K2 scope kernel
plan:        rattle-gate-kernel
plan-rev:    2 (draft)
difficulty:  difficult (new language, proofs)
impact:      high: it becomes part of the push gate
model:       high
worker:      K2-trial winner (r2). Until then no lane declares `formal`
reviewer:    the trial lane that does not implement, plus the orchestrator reading every contract
files:       see tasks/rattle-k2-scope-kernel.md
verify:      cd kernel/a2m-kernel && bazel build //... && bazel test //...
depends on:  K0, K1; review-K2
delegation:  queue: waits for K0 and the K2-trial result
JEV:         unavailable; high impact, so the assignment is held
assessment:  none
recovery:    none
Hermes:      unavailable
external:    unavailable
skills:      rattle and antt skills from anthropics/rattle/skills (to be installed for the worker)
review:      deep: every `requires`/`ensures` read against the spec; grep for proved = False / unproved / axioms
```

```text
task:        K3 dispatch kernel
plan:        rattle-gate-kernel
plan-rev:    2 (draft)
difficulty:  difficult
impact:      high: it becomes part of the dispatch gate
model:       high
worker:      same decision as K2
reviewer:    as K2, plus a line-by-line check of gate_spec against plan.mjs dispatchGate
files:       see tasks/rattle-k3-dispatch-kernel.md
verify:      cd kernel/a2m-kernel && bazel build //... && bazel test //...
depends on:  K0, K1, K2; review-K3
delegation:  blocked (as K2)
JEV:         unavailable; high impact, held
assessment:  none
recovery:    none
Hermes:      unavailable
external:    unavailable
skills:      rattle, antt
review:      deep
```

```text
task:        K4 gate-push host
plan:        rattle-gate-kernel
plan-rev:    2 (draft)
difficulty:  moderate
impact:      high: a host bug in enforce mode could block or pass every push (default off limits it)
model:       standard, with a high-class reviewer
worker:      codex / gpt-6.1-sol (core implementation, verified 2026-12-18)
reviewer:    kilocode (review), separate session
files:       see tasks/rattle-k4-gate-host.md
verify:      cargo test -p a2m-dispatch && cargo clippy -p a2m-dispatch --all-targets -- -D warnings && cargo fmt --check && bash crates/a2m-dispatch/tests/parity.sh
depends on:  K1; review-K4
delegation:  delegate (pending Hermes)
JEV:         unavailable; high impact, so held until JEV answers or the operator accepts the gap
assessment:  none
recovery:    none
Hermes:      unavailable
external:    unavailable
skills:      not used
review:      standard depth plus the fail-closed matrix in the brief
```

```text
task:        K5 agent2mind dispatchGate host
plan:        rattle-gate-kernel
plan-rev:    2 (draft)
difficulty:  moderate
impact:      high (same reason as K4)
model:       standard, with a high-class reviewer
worker:      opencode / azure-foundry/gpt-5.6-sol (API & integration, verified 2026-12-18), in an agent2mind checkout
reviewer:    codebuddy / kimi-k3.1-pro (review), separate session
files:       see tasks/rattle-k5-node-host.md (agent2mind paths)
verify:      npm test (agent2mind)
depends on:  K1; review-K5
delegation:  delegate (pending Hermes; the agent2mind project's own fleet.json must have a matching lane)
JEV:         unavailable; high impact, held
assessment:  none
recovery:    none
Hermes:      unavailable
external:    unavailable
skills:      not used
review:      standard
```

## Open decisions for the operator

1. ~~Which option for the `formal` capability~~: option 1, lane trial (operator, 2026-12-24).
2. K0: which host bootstraps Rattle, and at which commit.
3. Whether K4/K5 may proceed with `JEV: unavailable` (high impact under the contract means hold).
