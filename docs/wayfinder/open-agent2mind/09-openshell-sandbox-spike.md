# OpenShell first-sandbox spike on mlk-server

Type: `wayfinder:task` (HITL: changes the host; operator approved 2026-12-06) · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

Run one real headless agent Dispatch in an OpenShell v0.1.11 sandbox on mlk-server, and record the
facts that the [Dispatch-to-sandbox execution model](06-sandbox-execution-model.md) waits on:

1. Do the launch checks (seccomp, memory, socket binding) pass under the host's Docker profile and
   AppArmor?
2. Is an npm-installed CLI identified by its script path or as `/usr/bin/node`?
3. Does a bind-mounted worktree plus the main `.git` work as UID 999:988, or is a per-Dispatch clone
   needed?
4. Can a sandbox reach agent2mind on 7317 or 7417 through `host.openshell.internal`?
5. Can an external credential driver resolve from `~/.config/agent2mind/providers/` without the
   gateway storing the value?

Needs operator approval first: it installs the OpenShell gateway as an `orca` user service and
enables bind mounts. Use a throwaway repo and a low-cost provider key; no production worktree.
Record what was done, every setting changed, and how it was removed.
