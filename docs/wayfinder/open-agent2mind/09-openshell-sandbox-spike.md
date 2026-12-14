# OpenShell first-sandbox spike on mlk-server

Type: `wayfinder:task` (HITL: changes the host; operator approved 2026-12-06) · Status: closed · Assignee: claude · Blocked by: —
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

## Resolution (2026-12-14)

Ran on mlk-server with OpenShell 0.1.11 (Docker driver), a throwaway repo and no provider key. Answers:

1. **Launch checks: pass.** A sandbox launched and ran under Docker's default seccomp profile and AppArmor
   with no changes. No sandbox ever failed its qualification probes.
2. **npm CLI identity: the interpreter, not the script.** A policy that allowed only the script path
   (`/tmp/probe.js`, run directly or via `node`) was denied (`EACCES`); allowing `/usr/bin/node` worked for
   both. So a network rule for a node-based agent CLI must allow `node`, which also lets any other node
   script in that sandbox use the same endpoints. Per-CLI scoping needs one sandbox per Dispatch.
3. **Worktree bind mount: works as UID 999:988, no per-Dispatch clone needed.** Bind-mounting the worktree
   and the main repo's `.git` at the same absolute paths (via `--driver-config-json` mounts), with the image
   `USER 999:988`, `git commit` succeeded and the commit landed in the host repo. Files written as the
   image's default UID 1000 were not writable later by 999, so the UID must be 999 from the start. The
   stock image has no git or node: Dispatches need our own image.
4. **Reaching agent2mind: not as deployed.** Sandboxes have no network and no proxy env; egress works only
   through a policy rule per binary and endpoint, which reached a test server on `host.openshell.internal`
   (a `curl` rule returned 200; a node request without a node rule was denied). But agent2mind 7317 listens
   only on the Tailscale IP `100.91.241.104`, 7417's service is inactive, and 7318/7399 are loopback-only
   (never allowed), so none is reachable from a sandbox today. A Dispatch that must call agent2mind needs
   it bound on an address the host gateway reaches, or a different path (results via the host).
5. **External credential driver: not tested.** It needs a gRPC driver implementing
   `credential_driver.proto` over a Unix socket (configured with `credential_drivers` plus
   `[openshell.credential_drivers.<name>]`); only database, Kubernetes-secrets and Vault drivers ship.
   Writing one is a build task, not a spike. Left as a decision in ticket 06.

Other facts that change the plan:

- **The gateway needs real auth, not the "unauthenticated" shortcut.** With `allow_unauthenticated_users`
  the Docker driver refuses to launch ("docker sandboxes require launch-scoped gateway authentication").
  It needs the JWT signing keys and TLS from `openshell-gateway generate-certs` (written to
  `OPENSHELL_LOCAL_TLS_DIR`), with mTLS user auth, `grpc_endpoint` set to the `https://` address and
  the CLI pointed at it (`-g` plus `--gateway-endpoint`; `gateway add` opens a browser login and fails
  headless). `generate-certs` also installs CLI mTLS files under `~/.config/openshell`.
- **Cold start:** the gateway takes about 25 s to start listening; the first sandbox pulls images (about
  20 s), later ones start in under a second. A gateway started inside a tool shell dies with the shell:
  run it detached (`setsid nohup`).
- **Settings changed** (scratch only): schema-2 gateway config with `enable_bind_mounts`,
  `allow_driver_config`, `resource_admission.enabled = false`, `supervisor_network_mode = "host"`;
  loopback bind 127.0.0.1:17670, mTLS. No systemd service was installed.
- **Removal:** killed the gateway and driver processes and a test web server; deleted all sandbox
  containers; removed the spike image and the pulled `quay.io/ai-openshell/*` and `nvcr.io` images;
  deleted `~/.config/openshell` and `~/.local/state/openshell` (neither existed before) and the scratch
  directory with its keys. Port 17670 is free again.
