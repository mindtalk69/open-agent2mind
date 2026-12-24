# Rattle gate kernel: verified dispatch and push decisions

Status: **draft r1 (2026-12-24)**, plan `rattle-gate-kernel`. Owner: orchestrator. Not authorized for dispatch.
Security-sensitive: workers implement the protocol and theorems below exactly and may not weaken them. Changes
come back to the orchestrator.

## Goal

Two decisions in the fleet must never be wrong in the permissive direction:

1. **Push gate** (`gate-push`, `crates/a2m-dispatch/src/gate/`): a worker's diff may merge only if every changed
   file is in the brief's `Files:` list, no test was deleted, and no test was skipped.
2. **Dispatch gate** (`dispatchGate` in agent2mind `src/plan.mjs`): a task may launch only from the current,
   authorized, unblocked plan revision, once, after its dependencies, and never into a workspace another active
   task holds.

Both are tested today, and both have had permissive bugs: the 2026-12-24 fail-closed fix (`tasks/a2m-gate-fail-closed.md`)
and the trailing-space bug the parity harness found. This design moves the **decision** (not the I/O) of both into
a small program written in [Rattle](https://github.com/anthropics/rattle), with machine-checked contracts that state
the safety properties. The existing Rust and Node code keeps running, and the kernel first runs beside it in
shadow mode, then as an extra check that can only make a decision stricter.

## Why Rattle fits here, and only here

Rattle is a Rust-like, dependently typed language whose contracts are proved down to the x86-64 Linux executable.
It is a research preview, not security audited, builds only `x86_64-linux` (musl, no glibc), uses Bazel, and has no
package registry or release binaries. Building the compiler takes 4-6 hours on 12 cores with 32 GiB.

So Rattle is **not** a replacement for the Cargo workspace, the Tauri desktop app (Windows and macOS), or the Node
service. It is suited to one small, pure, total function with a sharp specification that runs on the Linux server,
where both gates already run. Because the kernel only ever adds a refusal (below), a bug or a hole in Rattle cannot
make the fleet more permissive than it is today.

## Architecture

```
            ┌──────────── host (unchanged I/O) ────────────┐
 brief ───▶ │ gate-push (Rust): parse brief, run git diff   │──┐  facts (A2MK1 stdin)
 git   ───▶ │ dispatchGate (Node): normalize plan, workers  │  ├──────────────▶ a2m-kernel (Rattle, x86-64 Linux)
            │ host verdict                                  │◀─┘  verdict (stdout, exit code)
            └──────────── combine per A2M_KERNEL_MODE ──────┘
```

- **Kernel**: `kernel/a2m-kernel/`, a Bazel module outside the Cargo workspace. One binary, two subcommands,
  `scope` and `dispatch`. No network, no files, no environment: stdin to stdout only.
- **Host**: keeps parsing (brief text, `git diff`, plan JSON, worker capacity, JEV assessment, lane freshness).
  It computes the facts, sends them to the kernel, and combines the two verdicts.
- **Trusted, not proved**: the host's fact extraction, the kernel's Rattle frontend (source to MIR, per Rattle's
  threat model), and the x86/Linux model's match to the real machine. The input parser inside the kernel is
  proved total and fail-closed, but its correspondence to the host's serializer is checked by tests only.

## Wire protocol `A2MK1`

All strings are byte strings, sent as netstrings: `<decimal length>:<bytes>,`. Paths may contain any byte,
newlines included. Integers are decimal ASCII. Booleans are `0` or `1`. Fields come in the order shown, each on
its own line. Anything else (a missing field, extra bytes, a length over 1 MiB, more than 100 000 items, a
non-digit) is a protocol error.

### `scope`

```
A2MK1 scope
claimed <n>
<netstring> × n
changed <n>
<netstring> × n
deleted <n>
<netstring> × n
skip <0|1>
```

`changed` is `git diff --no-renames --name-only` plus both paths of each move, in git's order. `deleted` is the
host's deleted-test list. `skip` is the host's added-skip-marker scan (`is_skip_line`; it stays in Rust, because
it is text matching over the diff, and the parity harness covers it).

### `dispatch`

```
A2MK1 dispatch
plan_state <state>            one of the 13 PLAN_STATES
revision <n>
requested <n>                 already defaulted and floored by the host, as plan.mjs does
auth_revision <n|none>
blocking_unresolved <n>
task_found <0|1>
task <id-netstring> <task_state> <origin_reviewer_gate 0|1> <reviewer_reject 0|1> <revalidation 0|1> <brief_complete 0|1>
deps <n>
<id-netstring> × n
tasks <n>                      every task in the plan, the requested one included
<id-netstring> <task_state> files <k> <netstring>×k deps <m> <id-netstring>×m     × n
assessment <ok|required-missing|not-required>
coordinators_valid <0|1>
assignment <none|unassigned|queued|assigned>
assignee_is_coordinator <0|1>
```

The host still decides assessment validity, lane eligibility and freshness, because those read clocks, capacity
and model evidence. The kernel decides everything about plan state, revisions, task state, dependencies and
workspace overlap.

### Verdict

One line on stdout, then exit:

| Line | Exit |
|---|---|
| `A2MK1 accept` / `A2MK1 dispatch` | 0 |
| `A2MK1 escalate <criteria,comma,separated> extra <n> <netstring>×n` (scope) | 1 |
| `A2MK1 blocked <code> duplicate <0|1>` (dispatch) | 1 |
| `A2MK1 error <code>` | 2 |

Dispatch block codes are exactly the codes `dispatchGate` emits today, in its order: `plan-cancelled`,
`stale-revision`, `plan-draft`, `plan-validating`, `plan-needs-revision`, `decision-review-required`,
`plan-accepted`, `plan-not-ready`, `authorization-missing`, `blocking-findings`, `task-unknown`, `task-cancelled`,
`already-dispatched`, `task-needs-revision`, `task-awaiting-decision`, `task-blocked`, `revalidation-pending`,
`task-brief-incomplete`, `dependency-pending`, `workspace-conflict`, `assessment-required`,
`invalid-coordinators`, `no-eligible-lane`, `assignment-queued`. (`plan-missing` stays in the host: with no plan
there is nothing to send.)

## Theorems the kernel must prove

Every function is `#[total]`. A proof may not use `proved = False`, `unproved`, `axioms`, or a weakened contract.
The open goal list must be empty: `bazel build //...` exits 0.

### Scope (`scope`)

- **S1 soundness**: the verdict is `accept` only if `changed ⊆ claimed`, `deleted = []` and `skip = 0`.
- **S2 completeness**: if those three hold, the verdict is `accept`.
- **S3 exact extras**: `extra` is `changed` with the members of `claimed` removed, order kept, duplicates kept.
- **S4 criteria order**: the failed criteria are the subsequence of `[scope, test_deleted, test_skipped]` that fail.
- **S5 fail closed**: `claimed = []` gives `error no_files_list`, never `accept`. (Today's host rule, from
  2026-12-24.)

### Dispatch (`dispatch`)

Write the reference as an AnTT spec function `gate_spec` that is a line-by-line transcription of the ordered checks
in `dispatchGate`, then prove the implementation equal to it (**D0**). D1-D7 are then proved about `gate_spec`, so
they hold for the binary:

- **D1 cancellation wins**: `plan_state = cancelled` gives `blocked plan-cancelled`, whatever else holds.
- **D2 authorized revision only**: `dispatch` implies `requested = revision`, `auth_revision = revision`,
  `blocking_unresolved = 0`, and `plan_state ∈ {ready, authorized, executing, verifying}`.
- **D3 at most once**: a task in `dispatched`, `running` or `accepted`, or in `verifying` without
  `reviewer_reject`, never gets `dispatch`, and gets `duplicate 1`.
- **D4 dependencies first**: `dispatch` implies each listed dependency is a task in the plan whose state is
  `accepted`, or `verifying` when `origin_reviewer_gate = 1`.
- **D5 no shared workspace**: `dispatch` implies no other task in `dispatched`, `running` or `verifying` has a file
  overlapping the task's files, unless one transitively depends on the other. Overlap is exactly `fileOverlap` in
  `plan.mjs` (equal; `x*` prefix on either side; one a directory prefix of the other).
- **D6 no coordinator**: `dispatch` implies `assignee_is_coordinator = 0` and `coordinators_valid = 1`.
- **D7 total dependency walk**: the transitive-dependency check terminates on cyclic `dependsOn` graphs (a visited
  set bounds it; the measure is the number of unvisited ids).

Also prove **S/D-parse**: the parser is total, and any input it does not accept fully gives `error protocol`.

## Modes and combination (host side)

`A2M_KERNEL` names the binary. `A2M_KERNEL_MODE` is `off` (default), `shadow`, or `enforce`.

| Mode | Kernel missing, crashes, times out (2 s) or prints garbage | Kernel and host disagree |
|---|---|---|
| `off` | not called | — |
| `shadow` | host verdict; one divergence record | host verdict; one divergence record |
| `enforce` | gate-push exit 2 `kernel_unavailable`; dispatch `blocked kernel-unavailable` | the stricter verdict wins (below) |

In `enforce`, the result permits only if **both** permit. If the host permits and the kernel refuses, the kernel's
line is reported. If both refuse, the host's code is reported (the operator sees the same codes as today).

Divergence records go to `<state>/kernel/divergence.jsonl`: timestamp, subcommand, kernel version (git commit of
the Rattle source and Rattle toolchain commit), sha256 of the stdin facts (not the facts, which may name private
paths), both verdicts. The host also keeps the last 50 divergent inputs under `<state>/kernel/cases/` with mode
0600 so they can become fixtures.

`enforce` is accepted only on `x86_64` Linux. Elsewhere (Windows gate-push, macOS) the host refuses to start with
`A2M_KERNEL_MODE=enforce`, and treats `shadow` as `off` with one notice. The desktop app is not affected: it runs
neither gate.

Promotion `shadow` → `enforce` is an operator decision after 14 days or 200 real gate calls with zero unexplained
divergences.

## Differential testing

A fixture corpus in `kernel/fixtures/` holds `{facts, expected verdict}` pairs generated from the two current
implementations, not written by hand:

- scope: from `crates/a2m-dispatch/tests/gate.rs` cases and the parity harness, plus generated edge cases (empty
  sets, duplicates, non-UTF-8 and newline paths, 100 000 items).
- dispatch: by enumerating `dispatchGate` in agent2mind over every plan state × task state × flag combination,
  plus random plans with up to 8 tasks and cyclic `dependsOn`.

The kernel's Bazel test, the Rust host test and the Node host test all run the same corpus. A disagreement is a
bug in one of the three, and it is resolved by evidence, not by changing the expected verdict to match.

## Out of scope

- Rewriting any Cargo crate, the Tauri app, or the Node service in Rattle.
- Proving the host's fact extraction (brief parsing, `git diff` reading, plan normalization).
- Proving `is_skip_line`, JEV assessment, lane freshness, capacity, or model selection.
- Windows and macOS kernels (Rattle has no such target).

## Risks

| Risk | Handling |
|---|---|
| Toolchain cannot be built or pinned | K0 is an operator task; every later Rattle task is blocked on it. Hosts work unchanged with `off`. |
| Rattle has known holes (research preview) | The kernel can only refuse more; `enforce` never permits what the host refuses. |
| No fleet lane has proven Rattle skill | K2/K3 need a new capability `formal`; see the plan. A bounded trial decides the lane. |
| The spec function drifts from `plan.mjs` | `gate_spec` is reviewed line by line against `dispatchGate`; the corpus catches drift; a change to `dispatchGate` requires a matching kernel change (rule added to agent2mind `AGENTS.md` in K5). |
| Kernel latency on every dispatch | One process per call, no I/O; the 2 s timeout is far above the expected few ms. Measured in K4/K5. |
