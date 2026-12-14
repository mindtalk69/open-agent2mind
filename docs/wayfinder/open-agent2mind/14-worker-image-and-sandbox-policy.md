# Worker image, policy generation and sandbox gateway setup

Type: `wayfinder:grilling` · Status: open · Assignee: — · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Question

What does a sandboxed Dispatch run in, under which policy, and how is the OpenShell gateway it talks to
set up on mlk-server? Settled inputs: [Dispatch-to-sandbox execution model](06-sandbox-execution-model.md)
(one sandbox per Dispatch, host worktree bind-mounted as 999:988, host gate, key via the gateway's default
store, no path to agent2mind) and [OpenShell first-sandbox spike](09-openshell-sandbox-spike.md)
(stock image has no git or node; a network rule for a node CLI must allow `node`; the Docker driver needs
mTLS plus JWT signing keys; the CLI connects with `-g` and `--gateway-endpoint`).

Decide:

- **Image:** one image for all lanes or one per agent CLI (codex, opencode, claude, kimi, …); what is baked in
  (git, node, the CLI, the test toolchains a task's verify command needs); who builds and versions it, and
  how it is rebuilt when a lane's CLI or model changes (see the lane probe follow-up).
- **Policy generation:** how the Core derives each Dispatch's policy from the Lane and its active Provider:
  filesystem (worktree and `.git` read-write paths, `run_as_user` 999:988), network (the Provider's model
  endpoints, per-binary rules, package registries if a verify step installs dependencies, no git push), and
  where the Provider endpoint list comes from (`providers.json`, OpenShell profiles for deepseek,
  opencode-go, hy4, kimi).
- **Gateway setup on mlk-server:** a systemd user service with generated mTLS and JWT keys, where state and
  keys live, how the Core (and the operator) connect headless, the loopback-only bind, and what the
  bind-mount opt-ins (`enable_bind_mounts`, `allow_driver_config`, resource admission off) mean for who may
  create sandboxes.
- **Sandbox mode per lane:** where the on/off switch lives (in `docs/agents/fleet.json` lane or in the
  Orchestration file from [Generic orchestration model](13-generic-orchestration-model.md)).
- **Observation in v1:** what the Core records from the sandbox log stream versus today's `.agent.log`.
