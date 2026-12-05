# Dispatch-to-sandbox execution model

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: [OpenShell integration surface](01-openshell-integration-surface.md), [OpenShell first-sandbox spike](09-openshell-sandbox-spike.md)
Map: [open-agent2mind](MAP.md)

## Question

How does one Dispatch map onto OpenShell? Decide:

- one sandbox per Dispatch, or one per Lane;
- where the git worktree lives, and whether `gate-push` runs inside or outside the sandbox;
- how a Provider binding and its fallbacks become sandbox credentials and network policy;
- what happens to `agent-dispatch` and `bin/agent-project` (wrap them or replace them);
- how restarts and cgroup isolation behave compared with today's worker-kill incidents;
- whether the worktree path coexists with sandboxes during the transition.
