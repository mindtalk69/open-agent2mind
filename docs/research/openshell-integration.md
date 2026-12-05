# OpenShell integration surface for running one Dispatch

Research for wayfinder ticket
[01-openshell-integration-surface](../wayfinder/open-agent2mind/01-openshell-integration-surface.md).
Researched 2026-12-06 against **OpenShell v0.1.11** (latest stable, released 2026-12-01; weekly
stable cadence). Sources: the docs at `docs.nvidia.com/openshell/latest` (raw markdown via `<page>.md`,
index at [llms.txt](https://docs.nvidia.com/openshell/latest/llms.txt)) and the source tree at tag
[`v0.1.11`](https://github.com/ai-openshell/openshell/tree/v0.1.11) (Apache-2.0).
In the citations below, `D:` is short for `https://docs.nvidia.com/openshell/latest/` and `R:` for
`https://github.com/ai-openshell/openshell/blob/v0.1.11/`.

## Summary

| Question | Answer |
|---|---|
| Lifecycle in Rust SDK / gateway API | Yes: create, wait_ready, exec (exit code), watch_logs (resumable), stop/start, suspend/resume, delete. The curated `SandboxSpec` **cannot set a policy or mounts**, so a Dispatch needs the raw tonic client for those. |
| CLI agent in a sandbox with a writable worktree | Feasible. Headless (`claude -p`, `codex exec`) as the canonical command, or interactive through TTY attach. A **writable host worktree needs a Docker bind mount**, which is off by default and needs an operator opt-in that the docs warn bypasses filesystem isolation. Git worktrees have an extra path problem. |
| Credentials as placeholders, mapped to the agent2mind vault | The agent sees only placeholders. The supervisor, outside the sandbox, swaps in the real value for allowed endpoints. The secret **does leave the vault file**: it goes to the gateway, then to the supervisor. An external credential driver (`credential_driver.proto` over UDS) could read `~/.config/agent2mind/providers/<id>.key` directly, so the gateway keeps no copy. |
| Network policy | Deny by default. Rules are per binary and per endpoint, with optional L7 inspection (`rest`, `mcp`, `websocket`, `graphql`, `json-rpc`, `tcp`). Model endpoints come from provider profiles. Git push needs an explicit `git-receive-pack` rule. Remote MCP uses `protocol: mcp` with per-tool rules. Loopback destinations are never allowed; host services go through `host.openshell.internal`. |
| Observation | Supervisor middleware (a gRPC service: inspect, deny or modify HTTP requests, responses and WebSocket text), gateway interceptors (`post_commit` audit of API operations), OCSF events (shorthand, JSONL, OTLP), OTel traces and an agent-trace relay, and the `WatchSandbox` log stream (only 2,000 lines in memory). |
| mlk-server host | Docker Engine 29.1.3 (needs ≥ 28.0): OK. No Podman. cgroup v2: OK. Kernel 6.8 with Landlock in the LSM list: OK on paper. rustc 1.100.0 (OpenShell needs ≥ 1.95): OK. Docker is **rootful**; `orca` is in the `docker` group, which is root-equivalent. |

## 1. Sandbox lifecycle: Rust SDK and gateway API

**SDK status.** `openshell-sdk` is "the asynchronous gateway client used by the OpenShell CLI and TUI".
It is consumed **from git, not crates.io**, pinned to the gateway's release tag
(`cargo add openshell-sdk --git https://github.com/ai-openshell/openshell --tag <release-tag>`).
It supports server-authenticated TLS and OIDC bearer auth. It does **not** support mTLS client certs
and does not read the CLI's gateway config.
([D:sdk/rust](https://docs.nvidia.com/openshell/latest/sdk/rust)).
Go, Python and TypeScript SDKs also exist (same llms.txt index).

**Curated API** (`crates/openshell-sdk/src/client.rs`, [R:](https://github.com/ai-openshell/openshell/blob/v0.1.11/crates/openshell-sdk/src/client.rs)):
`create_sandbox`, `create_sandbox_from_template`, `*_with_retry`, `get_sandbox`, `list_sandboxes`,
`wait_ready`, `exec`, `watch_logs`, `stop_sandbox`, `start_sandbox`, `suspend_sandbox`,
`resume_sandbox`, `delete_sandbox`, `wait_deleted`, workspace CRUD, and `raw_grpc_fresh()` for
anything else.

- **Create.** The curated `SandboxSpec` has `name, image, labels, environment, providers, gpu, command,
  tty, service_exposures, restart_policy` ([R:crates/openshell-sdk/src/types.rs](https://github.com/ai-openshell/openshell/blob/v0.1.11/crates/openshell-sdk/src/types.rs)).
  It has **no `policy` and no `driver_config`**. The proto `SandboxSpec` has both
  (`openshell.sandbox.v1.SandboxPolicy policy = 7`, `google.protobuf.Struct driver_config = 11`,
  [R:proto/openshell.proto](https://github.com/ai-openshell/openshell/blob/v0.1.11/proto/openshell.proto)).
  To give a Dispatch a per-task policy or a bind mount, either call the raw `CreateSandbox` RPC or
  set them up in a **sandbox template** and use `create_sandbox_from_template`
  ([D:how-it-works/sandboxes/templates](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/templates)).
- **Canonical command and exit code.** The trailing command is the sandbox's main process. Exit 0
  leaves the sandbox `Completed`; a nonzero exit leaves `Error` with condition `MainProcessFailed`.
  `--no-keep` deletes the sandbox after exit; `--detach --no-keep` hands the whole lifecycle to the
  gateway. Restart policy is `never` (default), `on-failure` or `always`.
  ([D:how-it-works/sandboxes/overview](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/overview#create-a-sandbox)).
  The result is `SandboxStatus.exit_code` (`optional int32`, "Signal exits use 128 + signal number")
  and `phase` (`PROVISIONING, READY, ERROR, DELETING, STOPPING, STOPPED, STARTING, COMPLETED, …`).
  The SDK exposes both as `phase` and `exit_code: Option<i32>`.
- **Limits on the command.** At most 256 arguments, 32 KiB each, 256 KiB total. At most 128 env vars,
  8 KiB each, no newlines. Send a long prompt with `sandbox upload` instead (same page).
- **Exec.** `ExecSandbox` is a server-streaming RPC (stdout chunk, stderr chunk, exit event).
  The curated `exec()` **buffers output to the end** and returns `ExecResult { exit_code, stdout,
  stderr }`; for live streaming, call `exec_sandbox` on the raw client (client.rs doc comment).
  `ExecSandboxInteractive` is bidirectional with TTY and resize support. Stdin is capped at 4 MiB of
  pending input (exit 74 on overflow). By default exec runs through `bash -lc`; `no_login_shell`
  skips that. ([D:…/sandboxes/overview#execute-a-command-in-a-sandbox](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/overview#execute-a-command-in-a-sandbox)).
- **Logs.** `watch_logs()` wraps `WatchSandbox`. It is loss-aware: each event has an opaque cursor,
  the client resumes after the last cursor, and `OUT_OF_RANGE` means a gap it cannot recover.
  **Main process stdout is *not* in `openshell logs`**. It goes to the workload container's stdout
  (`docker logs`). Output from `sandbox exec` reaches only the exec caller. The gateway keeps only
  2,000 lines per sandbox, in memory.
  ([D:observability/accessing-logs](https://docs.nvidia.com/openshell/latest/observability/accessing-logs)).
  *Consequence:* to capture a Dispatch transcript, run the agent through streaming `exec_sandbox`
  (or a TTY attachment), not only as the detached canonical command. Otherwise you must collect
  `docker logs` yourself.
- **Stop / start / delete.** Stop keeps the record, the policy, the providers and (on Docker with
  `persist_workspace = true`) the `/sandbox` volume. Start relaunches the canonical command.
  Delete removes everything.
  ([D:…/sandboxes/overview#stop-and-start-sandboxes](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/overview#stop-and-start-sandboxes)).
- **Errors.** The gateway returns structured failures with recovery actions
  ([D:sdk/api-errors](https://docs.nvidia.com/openshell/latest/sdk/api-errors)).

## 2. Running the work: CLI agents and a writable worktree

- **Agents.** The docs' own examples run `claude` (`openshell sandbox create --from …/claude-agent
  -- claude`) and smoke-test `claude -p 'reply with OK'` and `codex exec 'reply with OK'`
  ([R:providers/claude-code.yaml](https://github.com/ai-openshell/openshell/blob/v0.1.11/providers/claude-code.yaml),
  [R:providers/codex.yaml](https://github.com/ai-openshell/openshell/blob/v0.1.11/providers/codex.yaml)).
  A Pi coding-agent tutorial exists
  ([D:tutorials/run-pi-with-openrouter](https://docs.nvidia.com/openshell/latest/tutorials/run-pi-with-openrouter)).
  Interactive use works: `sandbox connect` attaches to the main process, replays 1 MiB of output and
  allows one stdin owner at a time; `exec --tty` opens independent shells. There is **no opencode
  provider profile** in `providers/`. One would have to be written, with its real endpoint and binary.
- **Image.** You bring an OCI image with the agent CLIs installed. The default
  `nvcr.io/nvidia/base/ubuntu:24.04` has none
  ([D:about/support-matrix](https://docs.nvidia.com/openshell/latest/about/support-matrix#workload-images)).
  The `openshell-sandbox` runtime binary is staged into the image by the driver (static musl).
- **Workspace.** On Docker or Podman, the image `WORKDIR` (default `/sandbox`) is the workspace.
  `persist_workspace = true` gives it a driver-owned named volume.
  ([D:how-it-works/sandboxes/runtimes](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/runtimes)).
- **Writable host directory.** The only way is a Docker `bind` mount through `driver_config`:
  `{"docker":{"mounts":[{"type":"bind","source":"/abs/host/path","target":"…","read_only":false}]}}`.
  The docs warn: "Bind mounts expose gateway-host files to the sandbox and can **bypass workspace
  isolation and filesystem policy**." They need `allow_driver_config = true`,
  `enable_bind_mounts = true` and `resource_admission.enabled = false` in the gateway's Docker driver
  config. Mount targets cannot replace the workspace root or `/opt|/etc|/run/openshell`.
  ([D:…/runtimes#docker-mounts](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/runtimes#docker-mounts)).
  The alternative without a bind mount is a labelled named volume, or `sandbox upload` in and
  `sandbox download` out. Upload respects `.gitignore` by default; download is limited to the
  sandbox working directory.
- **Filesystem policy.** Landlock allows only the listed paths. A `filesystem_policy` block sets
  `include_workdir` to false by default, so the mount target must appear in `read_write`. A symlink
  beneath a writable directory makes launch fail.
  ([D:how-it-works/policies/schema#filesystem-policy](https://docs.nvidia.com/openshell/latest/how-it-works/policies/schema#filesystem-policy)).
- **UID.** The workload runs as one non-root UID with no capabilities. On Docker or Podman this is the
  image `USER`, otherwise 1000. Override it with `process.run_as_user` / `run_as_group` in the policy
  ([D:…/runtimes#sandbox-user-identity](https://docs.nvidia.com/openshell/latest/how-it-works/sandboxes/runtimes#sandbox-user-identity)).
  Worktrees on mlk-server belong to `orca` (UID 999, GID 988), so a Dispatch must run as 999:988 or
  it cannot write the bind mount (inference from rootful-Docker bind semantics; not tested).
- **Git worktree caveat (inference, not tested).** A linked worktree's `.git` is a file holding an
  absolute `gitdir:` path into the main repository's `.git/worktrees/<name>`. Commits also write to
  the main repository's object store. Mounting only the worktree breaks git. The Dispatch must also
  bind-mount the main repository's `.git` read-write at the **same absolute path**, and list both
  paths in `filesystem_policy.read_write`. The other option is a standalone clone per Dispatch.

## 3. Credentials: placeholders and the agent2mind vault

**How placeholders work.** A *provider profile* (YAML: credentials → env vars + placement, endpoints,
binaries) defines a type. A *provider instance* holds the values. Attaching a provider puts
**opaque placeholders** in the sandbox environment. The supervisor, outside the workload boundary,
resolves a placeholder just before forwarding, and only if all three hold:

1. Network policy allows the binary and destination.
2. Host, port and path match the credential binding.
3. The placeholder sits in the declared location (header, query, path; `Authorization` accepts
   Bearer, token and Basic, so git-over-HTTPS Basic auth works).

Anything else fails closed (403 `credential_endpoint_mismatch`). Resolution needs HTTP inspection:
`tls: skip` and raw TCP tunnels get no injection.
([D:how-it-works/providers/overview](https://docs.nvidia.com/openshell/latest/how-it-works/providers/overview#how-credential-injection-works),
[D:how-it-works/providers/profiles](https://docs.nvidia.com/openshell/latest/how-it-works/providers/profiles)).
Middleware runs *before* injection, so it never sees the secret
([D:extensibility/supervisor-middleware](https://docs.nvidia.com/openshell/latest/extensibility/supervisor-middleware)).
Values passed with plain `--env` are visible to the agent; the CLI warns about credential-looking names.

**Where the values live.** The gateway stores them through one credential driver:

- Default: an AES-256-GCM encrypted SQLite store, with the KEK at
  `$XDG_STATE_HOME/openshell/gateway/credentials/key-encryption-key.bin`.
- Built-in alternatives: `kubernetes-secrets` and `vault`.
- External drivers: any gRPC service implementing
  [`proto/credential_driver.proto`](https://github.com/ai-openshell/openshell/blob/v0.1.11/proto/credential_driver.proto),
  over UDS (`transport = "uds"`, `socket_path`, optional `command`).

Only one credential driver can be enabled at a time.
([D:how-it-works/gateways/configuration#credential-drivers](https://docs.nvidia.com/openshell/latest/how-it-works/gateways/configuration),
[D:extensibility/drivers](https://docs.nvidia.com/openshell/latest/extensibility/drivers)).

The contract is `GetCapabilities`, `StoreCredential(provider, credential_key, value, …) → handle`,
`DeleteCredential`, `ResolveCredentials(handles) → values (+ optional expiry)`, and an optional
`ListCredentials`.

**Mapping onto `~/.config/agent2mind/providers/<id>.key`.** Two options:

- **(a) Import.** `provider create --credential KEY` reads the value from the environment, and the
  gateway re-stores it in its own encrypted DB. The secret is then held in two places.
- **(b) Write a small external credential driver** (Rust, UDS, running as the vault's owner) whose
  `ResolveCredentials` reads the vault file. `StoreCredential` would return a handle that names the
  vault id instead of persisting the value (it still receives a value on create; a design question).
  The gateway would keep only handles.

In both cases the real secret **leaves the vault file to the gateway process and the supervisor**
(the injecting proxy), but **never enters the sandbox workload**. "Without the secret leaving the
vault" holds only in the sense of "never visible to the agent".

There is also `GetProviderCredentials`, an RPC for mTLS operators that exports real values
(no CLI command). It is a leak surface to keep closed.

**Subscription credentials.** The `claude-code` profile carries `ANTHROPIC_API_KEY` / `CLAUDE_API_KEY`
as `x-api-key`. The docs state explicitly that it is a Console API key, "not a subscription token"
([D:how-it-works/providers/overview#inference-provider-access](https://docs.nvidia.com/openshell/latest/how-it-works/providers/overview#inference-provider-access)).
The `codex` profile carries `CODEX_AUTH_*` OAuth tokens (access, refresh, id, and account id),
refreshed via `auth.openai.com`. Credential refresh, OAuth2 refresh rotation, GitHub App tokens,
AWS SigV4 and Google are supported features of profiles.

## 4. Network policy: model endpoints, git push, MCP

- **Model.** Deny by default. A rule is `endpoints × binaries`. Binaries match the *real* executable
  path (symlinks resolved, file hashed on first use, denied if it later changes), and the rule
  covers child processes. With `protocol` set, each request is also inspected (L7), with
  `enforcement: enforce|audit` (audit is the default for inspected endpoints). Deny beats allow.
  ([D:how-it-works/policies/network-rules](https://docs.nvidia.com/openshell/latest/how-it-works/policies/network-rules)).
  Network rules hot-reload on a running sandbox; filesystem, Landlock and process settings do not.
- **Model endpoints.** These come from the provider profile (for example `api.anthropic.com`,
  `statsig.anthropic.com` and `sentry.io` for claude-code; `api.openai.com`, `chatgpt.com`,
  `auth.openai.com` and `ab.chatgpt.com` for codex). OpenAI-compatible hosts such as OpenRouter,
  DeepSeek or a self-hosted endpoint each need their own profile
  ([D:how-it-works/inference](https://docs.nvidia.com/openshell/latest/how-it-works/inference)).
  agent2mind's non-standard providers (deepseek, opencode-go, Tencent hy4, kimi, …) would each need
  a custom profile.
- **Git push.** The `github` profile allows clone and fetch only. Push needs a user policy rule
  allowing `GET …/info/refs*`, `POST …/git-upload-pack` and `POST …/git-receive-pack` for the one
  repository, on binary `/usr/bin/git`.
  ([D:tutorials/github-push-access](https://docs.nvidia.com/openshell/latest/tutorials/github-push-access)).
  SSH git (port 22) would need `protocol: tcp` or `tls: skip`, and then gets no credential injection
  and no inspection. For agent2mind, the simpler and safer design may be **no push from the sandbox
  at all**: the coordinator pushes from the host after review. That fits "only the coordinator
  dispatches" and the gate-push flow.
- **MCP.** `protocol: mcp` inspects Streamable HTTP MCP by method and tool name (`tools/call` +
  `tool:`), with version selection and sessionless handling
  ([D:…/network-rules#allow-mcp-tools](https://docs.nvidia.com/openshell/latest/how-it-works/policies/network-rules#allow-mcp-tools),
  [D:…/schema#mcp-rules](https://docs.nvidia.com/openshell/latest/how-it-works/policies/schema#mcp-rules)).
  `sandbox get` reports per-endpoint MCP connection status. A stdio MCP server runs inside the
  sandbox as a child process, so its own egress is governed by binary rules.
- **Host services.** Policy "never authorizes an outbound endpoint whose destination is loopback,
  link-local, or unspecified". `host.openshell.internal` "can still reach services on the gateway
  host". Exact hostnames may resolve to private addresses; wildcards need `allowed_ips`.
  ([D:…/schema#destination-fields](https://docs.nvidia.com/openshell/latest/how-it-works/policies/schema)).
  The agent2mind MCP and HTTP services on `127.0.0.1:7417` are therefore **not** reachable directly.
  The `100.91.241.104:7317` listener is a CGNAT address and may be reachable as an exact-IP endpoint;
  untested.
- **Policy advisor / prover.** An agent can propose rules after a denial. The prover formally checks
  a proposal against a boundary policy, and any new credentialed reach blocks auto-approval and waits
  for human review
  ([D:how-it-works/policies/advisor](https://docs.nvidia.com/openshell/latest/how-it-works/policies/advisor),
  [D:how-it-works/policies/prover](https://docs.nvidia.com/openshell/latest/how-it-works/policies/prover)).
  Draft-approval RPCs exist (`GetDraftPolicy`, `ApproveDraftChunk`, …); that open question belongs
  on the map's "Policy approvals" item.

## 5. Observation

- **Supervisor middleware.** A gRPC service implementing
  [`proto/supervisor_middleware.proto`](https://github.com/ai-openshell/openshell/blob/v0.1.11/proto/supervisor_middleware.proto)
  (`Describe`, `ValidateConfig`, then HTTP request hooks, HTTP response hooks and WebSocket client
  text messages). It is attached per policy entry and selected by destination host. It can allow,
  deny or modify; it fails closed by default.
  - It cannot see: WebSocket binary frames, server→client WebSocket messages, compressed or partial
    response bodies, `tls: skip`, h2c, raw TCP.
  - The docs warn the API is "still evolving … Expect to update your service when you upgrade".
  - Every invocation is logged as OCSF.

  ([D:extensibility/supervisor-middleware](https://docs.nvidia.com/openshell/latest/extensibility/supervisor-middleware),
  [configure](https://docs.nvidia.com/openshell/latest/extensibility/supervisor-middleware/configure),
  [operations](https://docs.nvidia.com/openshell/latest/extensibility/supervisor-middleware/operations)).
  This can observe model calls (request and response) for activity tracking.
- **Gateway interceptors.** A gRPC service on allowlisted unary mutation RPCs with phases
  `modify_operation` (allow, deny or JSON-patch), `validate`, and `post_commit` (observe only).
  Usable for "apply an approved policy to every new sandbox" and for audit.
  ([D:extensibility/gateway-interceptors](https://docs.nvidia.com/openshell/latest/extensibility/gateway-interceptors)).
- **OCSF events.** Network and HTTP decisions, process lifecycle, SSH sessions and config changes, in
  three forms: shorthand (always on), JSONL (`ocsf_json_enabled`), and OTLP log export.
  **OTel traces** cover the gateway, drivers and supervisors. The **agent-trace relay** sets
  `OTEL_EXPORTER_OTLP_ENDPOINT` to `192.0.0.8:4318` in the workload and forwards traces tagged with
  `openshell.sandbox.id`. Prometheus metrics are gateway-only.
  ([D:observability/overview](https://docs.nvidia.com/openshell/latest/observability/overview),
  [D:observability/logging](https://docs.nvidia.com/openshell/latest/observability/logging)).
  Claude Code and Codex can emit OTel natively, so the relay is a plausible replacement for part of
  claude-hooks observation (not tested).
- **Retention gaps.** Gateway logs are 2,000 lines in memory. The Docker supervisor `/var/log` is a
  64 MiB tmpfs, deleted with the container. `docker cp` cannot read it. Durable observation needs
  OTLP export or log shipping.

## 6. Host requirements and mlk-server (checked read-only, 2026-12-06)

| Requirement (source) | mlk-server | Status |
|---|---|---|
| Docker Engine ≥ 28.0 ([support matrix](https://docs.nvidia.com/openshell/latest/about/support-matrix#software-prerequisites)) | Docker 29.1.3 (Ubuntu package), cgroup driver systemd, runtimes `runc` + `nvidia` | OK |
| Podman 5.x + cgroup v2 + user socket (rootless path) | Podman not installed | n/a; Docker path only |
| cgroup v2 | `cgroup2fs`; controllers `cpuset cpu io memory hugetlb pids rdma misc` | OK |
| Landlock ABI ≥ 3, kernel ≥ 6.2 | Kernel 6.8.0-151 (Ubuntu 24.04.5); LSMs `lockdown,capability,landlock,yama,apparmor` | OK on paper |
| seccomp user-notif with `ADDFD_FLAG_SEND`, `process_vm_readv`, `SO_BINDTODEVICE` without capabilities | Not probed; OpenShell probes these at launch and fails closed. Docker's default seccomp and AppArmor profiles are active | **Unknown until a first sandbox launch** |
| glibc ≥ 2.28 for gateway packages | glibc 2.39 | OK |
| Rust ≥ 1.95 to build the SDK (`rust-version = "1.95"`; repo `rust-toolchain.toml` pins `1.95.0`) ([R:Cargo.toml](https://github.com/ai-openshell/openshell/blob/v0.1.11/Cargo.toml)) | rustc and cargo 1.100.0 (rustup stable) | OK for a dependent crate |
| KVM (MicroVM driver) | `orca` is in group `kvm` | Option available |
| Gateway as a systemd **user** service on `127.0.0.1:17670`; linger needed ([installation](https://docs.nvidia.com/openshell/latest/about/installation#linux)) | Linger=yes for `orca` | OK |
| Rootless? | Docker is rootful (`/var/run/docker.sock`, `orca` in `docker` group, which is root-equivalent). Only the Podman driver is rootless | **Not rootless** |
| OpenShell installed? | `openshell` not on PATH | Not installed (nothing was installed) |

The workload itself always runs non-root with no capabilities and `network=none`; only the supervisor
container has networking (host mode by default)
([D:about/architecture](https://docs.nvidia.com/openshell/latest/about/architecture)).

## Unknowns (not verifiable from docs, need a spike)

1. Whether the seccomp, task-memory and `SO_BINDTODEVICE` qualification probes pass under this
   host's Docker default profiles (and with AppArmor `apparmor_restrict_unprivileged_userns=1`).
2. Whether node-based CLIs (claude and codex installed through npm) are matched by binary identity as
   their script path or as `/usr/bin/node`. The profiles mention `node_modules/**` globs, so the
   identity crate seems to handle scripts, but this is unverified.
3. Whether the bind-mounted git worktree plus common `.git` works under Landlock with UID 999, and
   whether `persist_workspace` / bind mounts interact with `--no-keep` cleanup.
4. Whether `host.openshell.internal` or the exact-IP CGNAT address reaches agent2mind's 7317/7417
   services from a sandbox in host supervisor network mode.
5. Whether an external credential driver can avoid persisting on `StoreCredential` (the contract
   expects it to store a value and return a handle). No example of an external driver was checked.
6. Whether the Claude Code subscription (OAuth) login, as opposed to an API key, can be carried as a
   placeholder. No profile exists for it; the docs require a Console API key.
7. Interface stability. Middleware is explicitly evolving. Stable APIs are backward-compatible only
   within patch releases; N-1 minor support; weekly releases
   ([RFC 0014](https://github.com/ai-openshell/openshell/blob/main/rfc/0014-release-stability/README.md)).
   Pin the SDK git tag to the gateway version.
