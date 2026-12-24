# agent2mind in VS Code on Windows, without Orca

Type: `wayfinder:grilling` · Status: closed · Assignee: claude · Blocked by: —
Map: [open-agent2mind](MAP.md)

## Operator direction (2026-12-22)

agent2mind must work inside **VS Code on Windows directly**, with **no Orca**: no Orca app, no `orca`
service account, no mlk-server paths, no Remote-SSH. A user installs it, opens a project in VS Code, and the
orchestrator plans, dispatches, gates and reviews from there.

[Ticket 19](19-orchestrator-in-vscode-smoke.md) does not prove this. It runs VS Code over Remote-SSH to
mlk-server as `orca`, using the server's tooling: VS Code as a window onto the Orca host. Its result stays
useful for that remote mode only.

## Facts at the start (2026-12-22, read from agent2mind `main`)

What already works with no Orca:
- **MCP tools.** `.mcp.json` starts `node mcp/capabilities.mjs` over stdio; any Claude Code, the VS Code
  extension included, loads them.
- **Dashboard.** `src/runs.mjs` `runtimeContext()` has a `standalone` mode; the Orca monitor
  (`src/orca-monitor.mjs`) reports "Orca unavailable" and the rest renders.
- **Paths.** `src/paths.mjs` takes `AGENT2MIND_*` overrides and already splits lists with `path.delimiter`
  for Windows.

What still ties it to Orca or to mlk-server:

| Piece | Where | Problem |
|---|---|---|
| Dispatcher | `/usr/local/bin/agent-dispatch`, 242-line bash | Not in the repo or the npm package (`package.json` `files`); line 3 hard-codes `/home/mlk/projects/agent2mind/.agents/bin`; bash, so no native Windows |
| JEV diff gate | `/usr/local/bin/gate-push`, 122-line bash | Not in the repo; defaults to `/etc/jev/api-key` and `/var/log/jev/gate.jsonl`; bash |
| Dispatcher path | `src/paths.mjs` `DISPATCH` | Defaults to `/usr/local/bin/agent-dispatch` |
| Service account | `src/runs.mjs` `AGENT2MIND_SERVICE_USER` | Defaults to `orca`; any other user is flagged "limited" |
| Model catalog | `src/paths.mjs` `CATALOG` | `~/.config/orca/agent-model-catalog.json` |
| Instruction files | `CLAUDE.md`, `AGENTS.md` | Hard-code `/srv/orca/briefs`, `gate-push` paths and the `orca` account |
| Worktrees | dispatcher `AGENT_WT_ROOT` | Default `<repo>/../.worktrees/<repo>` is portable; the server overrides it |

Related decisions: the product is a headless Core with front ends ([ticket 10](10-plugin-and-addin-hosts.md));
VS Code runs the orchestrator in whichever agent tool serves its model, and our extension is a read-only
webview ([ticket 17](17-vscode-host-and-orchestrator-eligibility.md)); workers run in OpenShell sandboxes
([ticket 06](06-sandbox-execution-model.md)), which are Linux-hosted.

## Question

What does agent2mind need so the whole loop (plan, dispatch, gate, review, merge) runs from VS Code on a
Windows machine with no Orca?

Decide:
- **Where the dispatcher and the gate live:** ship them in agent2mind (`bin/`, on the npm package), port them
  to Node so they run natively on Windows, or wait for the Rust Core to own dispatch.
- **Windows support level:** native (PowerShell/cmd, Windows paths, no bash), WSL-only, or Git Bash;
  which worker CLIs exist on Windows at all.
- **Local layout:** where briefs, worktrees, the gate log and the JEV key live per user (under the agent2mind
  state folder?), with the `/srv/orca/...` and `/etc/jev` paths kept only as a server override.
- **Account defaults:** service user = the current user; the catalog path no longer under `~/.config/orca`.
- **Instruction files:** generate host-neutral `CLAUDE.md` / `AGENTS.md` text from agent2mind settings
  instead of fixed server paths.
- **Sandboxes on Windows:** workers run unsandboxed locally, in WSL, or on a remote Linux host; how this
  squares with ticket 06.
- **Pass bar:** a clean Windows machine with no Orca: install agent2mind, open a project in VS Code with an
  eligible agent tool, see the MCP tools, dispatch one bounded task, gate it, review it, merge it.

## Fog this ticket graduates

- "Orchestrator sandbox reach" (`agent-dispatch` worktrees and `/srv/orca/briefs`) is part of the local
  layout question above.

## Decisions (operator, 2026-12-22)

1. **Dispatcher and gate: Rust, as a drop-in replacement first.** A Rust crate plus an `agent-dispatch`
   binary with the same CLI (`init`, `run`, `list`, `log`, `clean`, `--base`, `--timeout`, `--bg`,
   `--no-setup`), the same `list` output and the same state files, so Hermes in Node needs no change (one
   owner per state file, [ticket 07](07-backend-porting-strategy.md)). The JEV diff gate (`gate-push`) moves
   into the same crate.
   - Per-agent launch quirks (stdin closed, agy's pty via `script`, goose's endpoint trim, flags and env now
     in `provider-adapters.mjs` and the `dispatch-patch.mjs` script rewrite) become one recipe table read from
     data. Every lane is re-probed once on the new dispatcher.
   - Order: (a) Linux on mlk-server, one lane at a time beside the bash script, `list` output must match;
     (b) Windows: Job Objects for kill-tree on timeout, ConPTY for agy, Windows paths and quoting, then the
     clean-machine pass bar; (c) the Core calls the crate as a library, and OpenShell sandbox mode plugs in
     per lane as [ticket 06](06-sandbox-execution-model.md) planned.
   - This brings forward ticket 06's "the Rust Core takes dispatch over later" without waiting for the Core.
     It also owns the local layout question below (the binary decides where briefs, worktrees, the gate log
     and the key live).
2. **Windows support level: native** (operator: "Windows directly"). No WSL requirement for the
   orchestrator loop. Which worker CLIs exist on Windows is still to be checked per agent.

3. **Local layout: under the agent2mind state folder.** Briefs, the gate log and the JEV key live in the
   per-user state folder (`AGENT2MIND_STATE`, default from `src/paths.mjs` `STATE_DIR`), decided by the new
   dispatcher. Worktrees keep the portable default `<repo>/../.worktrees/<repo>` (`AGENT_WT_ROOT`).
   `/srv/orca/briefs`, `/etc/jev/api-key` and `/var/log/jev/gate.jsonl` stay only as server overrides.
4. **Account defaults: the current user.** `AGENT2MIND_SERVICE_USER` defaults to whoever runs agent2mind, so a
   normal Windows login is not flagged "limited"; mlk-server sets `orca` explicitly. The model catalog path
   becomes configurable, defaulting to the state folder, with `~/.config/orca/agent-model-catalog.json` as the
   server override.
5. **Instruction files: built from agent2mind settings.** The dispatch and gate sections of `CLAUDE.md` and
   `AGENTS.md` are generated with the machine's real paths and commands instead of fixed `/srv/orca` paths
   and the `orca` account, the same way the lanes block is generated today.

6. **Workers on Windows: in WSL for now.** The orchestrator, VS Code, the dispatcher and the gate run natively
   on Windows; the dispatcher launches each worker inside WSL. This keeps the Linux launch recipes (agy's
   `script` pty, closed stdin) and the Linux worker CLIs, and leaves OpenShell sandbox mode possible later,
   since WSL is Linux ([ticket 06](06-sandbox-execution-model.md)). Native Windows workers (Job Objects,
   ConPTY) are deferred, not dropped. Points the implementation must settle and test:
   - **Worktree location:** inside the WSL filesystem (fast for the worker, reached from Windows as
     `\\wsl.localhost\<distro>\...`) or on the Windows drive (`/mnt/c/...`, slow for the worker). Gate,
     diff and merge must work on the chosen side.
   - **Timeout:** killing `wsl.exe` does not reliably kill the Linux process tree, so the timeout runs inside
     WSL (`timeout` around the agent command), and the dispatcher checks the tree is gone.
   - **Credentials and env:** provider keys reach the worker in WSL (`WSLENV` or the Linux profile), never
     written into the worktree.
   - **Distro:** which WSL distro, and who installs the worker CLIs in it.

## Resolution (2026-12-22)

agent2mind runs in VS Code on Windows without Orca through a Rust drop-in `agent-dispatch` (with the gate)
that runs natively on Windows and launches workers in WSL; per-user state folder for briefs, gate log and key;
current user as the account; generated instruction files. Pass bar: the clean-Windows test above.
