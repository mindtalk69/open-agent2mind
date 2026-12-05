# OpenShell integration surface for running a Dispatch

Type: `wayfinder:research` · Status: closed · Assignee: claude · Blocked by: —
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

## Resolution (2026-12-06)

**Feasible on paper; a hands-on spike is needed.** Checked against v0.1.11.

- **Lifecycle:** the Rust SDK (git dependency only, pinned to the gateway tag) covers create, exec,
  logs, stop and delete, with exit codes. The simple create call takes no policy and no mounts, so use
  raw gRPC or a template. For live output use the streaming exec call; `openshell logs` misses the
  agent's main output and keeps only 2,000 lines in memory.
- **Agents:** claude-code and codex have provider profiles; opencode needs one written. The agent CLIs
  must be baked into our own image.
- **Worktree read-write:** only a Docker bind mount works, and it needs three gateway settings changed
  that the docs warn bypass isolation. The UID must match `orca` (999:988). A worktree's `.git` points
  at the main repo by absolute path, so either mount that too or use a fresh clone per Dispatch.
- **Credentials:** the sandbox sees placeholders, bound to the calling binary, host and path, and fails
  closed. The secret still lives in the gateway and supervisor; an external credential driver
  (`credential_driver.proto`) can resolve from our vault so the gateway keeps only handles. Claude
  needs a Console API key, not a subscription login.
- **Network:** deny by default, with per-binary rules. Each non-standard provider (deepseek,
  opencode-go, hy4, kimi) needs a profile. No git push from the sandbox: the coordinator pushes from
  the host after review. Loopback is blocked; reach the host via `host.openshell.internal`.
- **Observation:** supervisor middleware (HTTP and WebSocket text only; API still changing), gateway
  interceptors, OCSF and OTLP export. Supervisor logs are lost when the container ends, so ship them.
- **mlk-server:** Docker 29.1.3, cgroup v2, Landlock, kernel 6.8 and rustc 1.100 all meet the
  requirements. Podman is absent, so this is the rootful Docker path only. OpenShell is not installed.

Findings: [`docs/research/openshell-integration.md`](https://github.com/mindtalk69/open-agent2mind/blob/research/openshell-integration/docs/research/openshell-integration.md)
on branch `research/openshell-integration` (ace92f3). The spike unknowns became
[OpenShell first-sandbox spike](09-openshell-sandbox-spike.md).
