# Worker image, policy generation and sandbox gateway setup

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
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

## Grilling (operator, 2026-12-14) — all recommendations accepted

1. **Image:** one base image `a2m-worker-base` (Ubuntu 24.04, git, node, python, common build tools, user
   999:988) plus one thin image `a2m-worker-<agent>` per CLI, built by a script from a per-agent recipe in the
   repo and tagged with the CLI version. Rebuild when a lane's CLI version changes or its probe fails.
   Verify toolchains live in the base image, so a task's verify command runs in the sandbox. Start with the
   lanes that already use API-key Providers and add others as their probe passes.
2. **Which lanes:** only lanes that resolve to an API-key Provider in the vault (e.g. opencode-go,
   azure-openai, deepseek, sumopod, openrouter). Native-login (subscription/OAuth) lanes, where
   `fleet.json` has `provider: null`, stay unsandboxed and are shown as "not isolated"; no login directory is
   ever mounted into a sandbox.
3. **Policy:** generated per Dispatch from `providers.json` plus the same per-agent recipe: a filesystem block
   (worktree and `.git` read-write, `run_as_user` 999:988) and one network rule, the Provider's endpoint
   (host:443) for the agent's binary (`node`, `python3` or a native path). No registries, no git push. A
   verify step that needs dependencies gets an explicit extra allow-list in the task brief, never implicit.
4. **Gateway:** a systemd user service for `orca` (linger is on), loopback only on 127.0.0.1:17670, state and
   keys under `~/.local/state/openshell` mode 0700, one mTLS client certificate held by the Core and
   created once by the operator with `generate-certs`. The certificate is root-equivalent on this host
   (bind mounts are enabled), like the `docker` group `orca` already belongs to: it is never copied to
   workers or other users, and rotation is regeneration. The Core refuses to create a sandbox whose mounts
   are anything other than that Dispatch's own worktree and `.git`.

Two smaller points were not asked separately; recorded as defaults, reversible in review:

5. **Per-lane switch:** a `sandbox` flag on the lane's filler in the Core-owned `orchestration.json`
   ([Generic orchestration model](13-generic-orchestration-model.md)), not in `fleet.json`, which agent2mind
   rewrites on Apply. A lane without an API-key Provider cannot turn it on (the Core rejects it).
6. **Observation in v1:** the Core writes the sandbox log stream to `.agent.log`, records the exit code and
   the policy used, and reports `worker_done`; richer supervisor-hook observation stays in the map's
   "Observation parity" fog.

## Resolution (2026-12-14)

Dispatches run in a per-agent thin image on a shared base, under a policy generated from the Provider
and per-agent recipe, on a loopback-only gateway run as an `orca` user service with a single Core-held mTLS
certificate. Only API-key lanes are sandboxed at first; subscription lanes stay on the host and are labelled
as not isolated.
