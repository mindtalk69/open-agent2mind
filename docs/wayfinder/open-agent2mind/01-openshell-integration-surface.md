# OpenShell integration surface for running a Dispatch

Type: `wayfinder:research` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

What does OpenShell v0.1.x actually offer for running one agent2mind Dispatch inside a sandbox?
Cover:

- **Sandbox lifecycle in the Rust SDK and gateway API:** create, exec, stream logs, stop, exit code.
- **Running the work:** whether an interactive or headless CLI agent (codex, claude, opencode) can
  run inside a sandbox with a git worktree mounted read-write.
- **Credentials:** how provider credentials become placeholders, and whether that can map onto
  agent2mind's per-account vault (`~/.config/agent2mind/providers/<id>.key`) without the
  secret leaving it.
- **Network policy:** policy for model endpoints, git push and MCP traffic.
- **Observation:** supervisor middleware or HTTP hooks usable for activity observation.
- **Host requirements on mlk-server:** Docker or Podman, Rust 1.95, rootless?

Primary sources: docs.nvidia.com/openshell/latest (`llms.txt`, architecture, extensibility, providers,
policies), github.com/ai-openshell/openshell.
