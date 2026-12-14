# Dispatch-to-sandbox execution model

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: [OpenShell integration surface](01-openshell-integration-surface.md), [OpenShell first-sandbox spike](09-openshell-sandbox-spike.md)
Map: [open-agent2mind](MAP.md)

## Question

How does one Dispatch map onto OpenShell? Decide:

- one sandbox per Dispatch, or one per Lane;
- where the git worktree lives, and whether `gate-push` runs inside or outside the sandbox;
- how a Provider binding and its fallbacks become sandbox credentials and network policy;
- what happens to `agent-dispatch` and `bin/agent-project` (wrap them or replace them);
- how restarts and cgroup isolation behave compared with today's worker-kill incidents;
- whether the worktree path coexists with sandboxes during the transition.

## Grilling (operator, 2026-12-14) — all recommendations accepted

1. **Granularity:** one sandbox per Dispatch, `--no-keep`, with a policy generated from that task's Lane and
   Provider binding. A fix-spec resend is a new Dispatch on the same branch. No per-Lane reuse, so a
   `node` network rule never spans tasks.
2. **Worktree and gate:** the host creates the worktree as today and bind-mounts it and the repo's `.git`
   at the same absolute paths, image `USER 999:988`. The worker only edits and commits. `gate-push`,
   push and merge run on the host after `worker_done`. The Dispatch records the base ref before start and
   the gate diffs exactly base..head (the `.git` mount is read-write, so other refs are not trusted).
3. **Dispatcher:** wrap now. `agent-dispatch` keeps its CLI, task files, logs and states and gains a
   sandbox mode that runs the agent command through `openshell sandbox create` with the generated policy;
   non-sandboxed lanes keep working, so the transition is lane by lane. The Rust Core takes dispatch over
   later; `agent-project` is untouched until then.
4. **Credentials:** use the gateway's default encrypted store for Phase 1. The Core creates an OpenShell
   provider from the vault file for the lane's active Provider, attaches it to that one sandbox and deletes
   it afterwards; the sandbox sees placeholders and a rule allowing that Provider's endpoint for the
   lane's binary. A fallback Provider is a new Dispatch attempt, never two credentials in one sandbox.
   A vault-backed credential driver is a later hardening task, not a Phase 1 prerequisite.
5. **Failures:** restart policy `never`. The Core owns the timeout (default 15m): it stops and deletes the
   sandbox, which kills the whole cgroup, so no orphaned children outlive a Dispatch. Exit code and
   `MainProcessFailed` map to today's done/timeout/error states and feed the existing recovery ladder
   (`assessment_failure`, then retry or reassign as a new Dispatch). CPU and memory limits come from the
   lane's profile.
6. **Reach:** no inbound path to agent2mind. The sandbox gets model endpoints only; the Core tails the
   sandbox log stream, writes `.agent.log` and state, and issues `worker_done` itself. Workers hold no
   dashboard token.

## Resolution (2026-12-14)

Each Dispatch runs in its own throwaway OpenShell sandbox with a host-created worktree bind-mounted as
999:988; the gate, push and merge stay on the host; `agent-dispatch` is wrapped (sandbox mode per lane)
until the Core replaces it. The active Provider's key is attached through the gateway's default store, with
fallbacks as new attempts. The Core enforces timeouts by deleting the sandbox, and reports for the worker
since the sandbox cannot reach agent2mind.
