# Map: open-agent2mind

Label: `wayfinder:map` · Tracker: local markdown in this folder of the private repo github.com/mindtalk69/open-agent2mind. Tickets are the `NN-*.md` files
beside this one; each carries `Type`, `Status`, `Assignee` (the claim) and `Blocked by`. The
**frontier** is every ticket with `Status: open`, no `Assignee`, and every `Blocked by` ticket closed.

## Destination

A hand-off **spec** for open-agent2mind, a new Rust project derived from agent2mind. It has a
Tauri desktop shell over the agent2mind web dashboard (gpui-kit app frozen, 2026-12-12), and its workers run inside OpenShell sandboxes. The spec covers the PRD,
the architecture, the ADRs and a phased build plan that the fleet can execute.

## Notes

- Decided while charting (2026-12-06, operator): new **fresh repo** `open-agent2mind`, not a fork and
  not a folder in this repo. Carry over the domain model (`CONTEXT.md`) and the data-file contracts
  (`strategy.json`, `providers.json`, `docs/agents/fleet.json`), not the JS code.
- **Staged Rust core.** Phase 1 is a client of agent2mind's existing HTTP API. Backend modules then
  port one at a time; the Node service stays authoritative and in production until a cutover.
- **OpenShell = worker execution only.** Each Dispatch runs in a sandbox; Provider credentials become
  OpenShell placeholders. Claude, Hermes and JEV stay Coordinators; only the coordinator dispatches.
- **Desktop app runs on the operator's workstation** and reaches mlk-server over the network.
- Prior context: nsh (Longbridge's sibling framework) was deferred on 2026-12-03 "until desktop". gpui-kit
  sends web, mobile and embedded targets to nsh.
- Skills for every session: `grilling` + `domain-modeling`; `research` for research tickets;
  read `docs/orchestration-policy.md` before any decision on dispatch or credentials.
- **Product direction (operator, 2026-12-10).** The product is **open-agent2mind**: a standalone product
  built on agent2mind (its domain model, data contracts and behaviour), not a viewer bolted onto it. Goal
  beyond the desktop app: ship it as a **plugin** too, so the same model architecture can run on its own
  (self-hosted) or as an add-in inside hosts such as **Orca, T3 and VS Code**. Keep domain logic in
  GPUI-free Rust (for example `app/src/arch_model.rs`) so a later crate split can serve every host. See
  [ticket 10](10-plugin-and-addin-hosts.md).
- Plan, don't do: tickets produce decisions, not code. **Override (operator, 2026-12-06):** draft the spec
  now from the decisions so far ([PRD r1](../../spec/PRD.md), [Phase-1 build plan](../../spec/phase1-build-plan.md)),
  marking each open ticket as OPEN, and distribute Phase-1 tasks that no open ticket blocks to the fleet.

## Decisions so far

<!-- one line per closed ticket -->

- [Backend porting order and Node/Rust coexistence](07-backend-porting-strategy.md): Rust in front proxying to Node on loopback; port proxy+scopes, then live feed, then jsonl reads, policy writes last; one owner per state file; black-box HTTP contract suite is the parity bar.

- [Desktop-to-server access and auth](05-remote-access-auth.md): the Tauri shell spawns an SSH tunnel to a loopback port; token in the OS keychain (file fallback); enforced read-only and later writes need scoped tokens.

- [gpui-kit fit for a remote fleet dashboard](02-gpui-kit-fit.md): feasible. Bring your own reqwest + SSE; Architecture graph is custom `canvas`; pin Kit exactly; Windows has no headless renderer.
- [agent2mind API and data-contract inventory](03-agent2mind-api-inventory.md): 77 routes; one SSE live feed; single shared token, no scopes; policy gates written by CLI/MCP/supervisors, not HTTP, so file formats are the real contract.
- [OpenShell integration surface for running a Dispatch](01-openshell-integration-surface.md): feasible on paper; worktree needs isolation-bypassing bind mount + UID match; credential driver can keep secrets in our vault; no push from sandbox; host meets requirements, spike needed.
- [Phase-1 desktop client scope and workstation target](04-phase1-client-scope.md): native Windows; Live runs + Fleet + Plans/Assessments/Coordination; strictly read-only; in-app alerts; Architecture graph in Phase 1b. Amended: develop on Linux (mlk-server), ship for Windows (CI job + operator smoke test).
- [Desktop client layout prototype](08-client-layout-prototype.md): sidebar with five destinations and master-detail views; log under the runs table; no DockArea in Phase 1 (PRD R14 revised). Design in `docs/spec/ui-design.md`.
- [Plugin and add-in hosts](10-plugin-and-addin-hosts.md): a headless Rust Core is the product; the desktop app and web plugins (Orca, then VS Code; T3 parked) are front-ends. Spec records constraints only; plugins follow desktop Phase 1. Orchestrations become user-defined per project ([Generic orchestration model](13-generic-orchestration-model.md)).

- [Native-login lanes in sandboxes](15-native-login-lanes-in-sandboxes.md): OpenShell can carry an OAuth login via a refresh profile (Codex example), so ticket 01's "no OAuth path" is outdated; most `provider: null` lanes are really API-provider lanes and become sandboxable by registering their keys; per-lane choice is the operator's at enable time.
- [Worker image, policy generation and sandbox gateway setup](14-worker-image-and-sandbox-policy.md): base image + thin per-agent image; policy generated from providers.json + per-agent recipe (provider endpoint only, no git push); only API-key lanes sandboxed first; loopback gateway as `orca` user service with one Core-held mTLS cert; `sandbox` flag lives in `orchestration.json`.
- [Dispatch-to-sandbox execution model](06-sandbox-execution-model.md): one throwaway sandbox per Dispatch; host worktree bind-mounted as 999:988, gate/push/merge on the host; wrap `agent-dispatch` lane by lane; Provider key via the gateway's default store (vault driver later), fallbacks as new attempts; Core enforces timeout by deleting the sandbox and reports `worker_done` itself; no sandbox-to-agent2mind path.
- [OpenShell first-sandbox spike](09-openshell-sandbox-spike.md): sandboxes launch fine and a 999:988 bind-mounted worktree commits; node CLIs are matched as `node`; agent2mind's ports are unreachable from a sandbox as deployed; the gateway needs mTLS + JWT keys; credential driver untested.
- [Generic orchestration model](13-generic-orchestration-model.md): per-project, versioned, Core-owned `docs/agents/orchestration.json` over the Strategy roster (Full derived from today's files if absent); light templates drop optional role kinds; in-flight dispatches finish on their old revision; prices from external evidence, unknown stays unknown; read-only in Phase 1, file edits now, UI after scoped tokens.

- [VS Code host and orchestrator eligibility](17-vscode-host-and-orchestrator-eligibility.md): worth doing; the orchestrator is the user-assigned model in whichever VS Code agent tool serves it, gated by an external-score floor + JEV (at save and plan start) and a tool with MCP, shell and the instruction file; a weaker model only with a recorded per-revision waiver; our extension is a read-only webview after desktop Phase 1.

- [Orchestrator-capable models and their VS Code tools](18-orchestrator-capable-models-and-vscode-tools.md): scores depend on model + effort (Opus 5.5 is 59 at max, 48 at the default medium); Fable 5.2, GPT-6.3 Astra, Gemini 4 Neon lead; Claude Code extension and Copilot agent meet MCP + shell + instruction file, the Antigravity VS Code extension (`agy`) also qualifies with Gemini 4 Neon at High/Extra (AGENTS.md, MCP, sandboxed shell); proposed floor 58, for the operator to decide.

- [Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md): eligible = model + effort scoring at least the Opus 5.5 @ xhigh reference (58 on AA v5.0.2) **and** passing an internal orchestrator trial; unknown effort is not eligible; projects may only raise the floor; contract breaks demote; settings on one native tauri-ui page, read-only until scoped tokens, HTTP to the Core.

- [Orchestrator settings data and channels](21-orchestrator-settings-data-and-channels.md): open-agent2mind owns settings and writes via agent2mind's endpoints, which accept only the Core's key; agent2mind's Settings tab is read-only; eligibility keyed by provider + model + effort, fallbacks included, enforced in agent2mind's dispatch gate and against the session's reported model; front ends HTTP + SSE, agents MCP.

- [Settings page prototype](24-settings-page-prototype.md): variant D chosen; two animated tabs, Projects ("how demanding?" + profile + score vs floor + recommended button) and Profiles (cult-ui texture cards); tauri-ui + cult-ui on `tokens.css`; prototype on branch `prototype/settings-page`.

- [Settings for Assistant, Decisions and Reviewer](25-settings-for-assistant-decisions-reviewer.md): same variant D page for all four roles; the level switches roles on (Solo/Standard/Full); each role checked as model + effort against its own job with its own trial; MS Decision is backup for routine and challenger for high impact; Assistant optional on Normal; Reviewer read-only first.

- [Role settings in the prototype](26-role-settings-prototype.md): variant E chosen; each project card has one row per role (on or dimmed with the reason), Assistant toggle on Normal, MS Decision noted on Hard, Reviewer read-only; Profiles tab grouped by role.

- [Orchestrator floor per template](23-orchestrator-floor-per-template.md): Hard 58 (Opus 5.5 @ xhigh), Normal 55 (Sonnet 5.5 @ max), Small = trial passed + score ≥ 40 (admits MiniMax-M4, Kimi K3.1 Pro, Qwen4 Max, GLM-5.4, DeepSeek V4.1 Flash); one trial for all; lowering a level is confirmed; other roles gated by their own trial; run cost shown in rupiah.

- [Scoped tokens](22-scoped-tokens.md): scopes read / operate / settings, agents never get settings; per-host named tokens stored as hashes; the Core key lives with the shell, ideally on the operator's desktop, in the OS store with an optional password lock; legacy `A2M_TOKEN` until cutover, tokenless loopback read-only now.

- [Cutover criteria and rollback](16-cutover-criteria.md): per-step cutover; shadow ≥ 7 days with zero diffs + contract suite + JEV evidence + operator sign-off; drained switch, 14-day rollback window with frozen file formats; ownership file makes Node writers refuse; Node retires on a checklist, stopped 30 days before removal.

- [A2A gateway in open-agent2mind](28-a2a-gateway.md): new `propose` scope for A2A callers; only the orchestrator or operator approves (coordinator vs worker tokens); Node gateway kept, then ported as its own cutover step after an SDK fit check; existing contract is the parity bar; shell gets a Proposals tab with untrusted caller text framed.

- [Brief drafting at approval](30-brief-drafting-at-approval.md): the project's orchestrator (any vendor) drafts in a sealed tool-less call; Core checks paths, protected files, permission fields and verify commands; never auto-approved; drafts reach `tasks/` only at approval; vague requests become confirmed questions.

- [Agent-to-UI protocols](32-agent-ui-protocols.md): no A2UI or AG-UI work in Phase 1; if agent-drawn UI is wanted later, a fixed catalog we own, actions only return data (never operate or settings), renderer in the web dashboard with the Core forwarding (community `a2ui-rs` if it builds messages); no AG-UI adapter, the SSE live feed stays.
- [agent2mind in VS Code on Windows, without Orca](33-agent2mind-in-vscode-without-orca.md): Rust drop-in `agent-dispatch` + gate (same CLI and state files) runs natively on Windows and launches workers in WSL for now; per-user state folder; current user as account; generated instruction files; pass bar is a clean Windows machine with no Orca.
- [A2A spec conformance](31-a2a-spec-conformance.md): both gateways follow A2A v1 (missing `A2A-Version` rejected with -32009, `ErrorInfo` in error data); Node fixed first so shadow mode has no known diffs; 14-day logged grace period for callers without the header; contract and tests updated.
- [Rust A2A SDK fit check](29-rust-a2a-sdk-check.md): the official Rust SDK fits with workarounds (own handler and store, own card route, axum guard layers); two contract differences to settle: absent `A2A-Version` header, extra error `data`.

- **UI direction change (operator, 2026-12-12).** The desktop UI becomes a **Tauri 2 shell** that loads the agent2mind web dashboard from the server (no copy of `public/`); gpui `app/` is **frozen** (kept, not extended). This reverses the earlier "Rejected: WebView embed" and the gpui-kit-only stance. Pure connect/storage logic lives in the Tauri-free crate `crates/a2m-connect`. Design: [spec](../../superpowers/specs/2026-12-12-tauri-shell-design.md), plan: [plan](../../superpowers/plans/2026-12-12-tauri-shell.md).

## Not yet specified

- **A2A push notifications or streaming to callers:** after the Rust A2A SDK fit check.
- **Vendor-neutral wording:** contracts and docs that say "Claude-approved" or "Claude decides" become "orchestrator-approved" wherever the role, not the vendor, is meant.
- **Separate OS users for agents:** real isolation of the settings key from local agents on a shared host.
- **Score floors for Assistant, Decisions and Reviewer:** only once a benchmark is shown to predict tool use, judgement or code review; until then each role's trial is its floor.
- **The trials themselves:** the calibration objectives for the orchestrator, tool-use, judgement and code-review trials, and how a pass is scored.


- **Orchestration schema and validator:** the exact `orchestration.json` fields (now including orchestrator eligibility and the waiver record), how the Core derives Full from `fleet.json`/`roles.json`/`strategy.json`, and the invariant checks (specify when the Core's data model is drafted).
- **Spend recording:** where per-Dispatch token counts are captured (agent2mind logs today vs OpenShell supervisor hooks); ties to Observation parity.

- **Coordinators in the Rust core:** how Hermes, JEV and the assessment and plan gates talk to the
  Rust core (port them, or call the Node or MCP surface).
- **Policy approvals:** whether OpenShell's policy prover and human-review step for new credentialed
  reach go through JEV or the operator, and how they show up in the desktop client.
- **Phase 1b Architecture graph:** built. Revision 2 (2026-12-10) ported agent2mind's web Architecture
  (`arch-model.js`, `arch-motion.js`, `arch-fx.js`) to Rust with the same rules and timing; slices S0–S5 in
  [the plan](../../spec/architecture-graph-plan.md) section 9 all merged by 2026-12-11, with the S5 review
  fixes and follow-ups (see `tasks/ROUTING-LOG.md`). Remaining: the operator's visual check on Windows.
  Rejected: BUI (GPL, separate toolkit), WebView embed.
- **Shared instances:** several people using one Core install (accounts, permissions, shared editing of
  orchestrations); waits on remote access/auth and scoped tokens.
- **T3 Code add-in:** parked until T3 publishes an extension surface.
- **Fleet lanes for the build:** done 2026-12-11. A qwen lane exists (currently out of its prepaid model
  pack) and every lane in `docs/agents/fleet.json` declares `capabilities` (commit `29c4198`). Still open:
  no lane covers `perf`, `docs`, `migration` or `research` tasks.
- **Packaging and updates:** how the desktop app is distributed, built in CI and auto-updated.
- **Observation parity:** whether OpenShell's supervisor hooks can replace the activity, session and
  claude-hooks observation agent2mind does today.
- **Orca plugin:** what happens to the plugin that reads the 7417 instance.
- **VS Code panel:** the read-only webview extension over the Core (views, packaging, Marketplace or private VSIX, how it finds the Core); after desktop Phase 1 and the Orca repoint.

## Out of scope

- Fleet geo map in Rust ([ticket 11](11-fleet-geo-map.md)) and Architecture FX in GPUI ([ticket 12](12-architecture-fx-direction.md)): closed 2026-12-12, the Tauri shell reuses the web dashboard's own map and Architecture view; gpui `app/` is frozen.
- Browser or WebAssembly replacement of the current dashboard. The web dashboard stays in agent2mind.
- Mobile, terminal and embedded clients (nsh territory).
- Replacing Hermes or JEV with OpenShell's gateway.
- A full rewrite of the backend before any switch-over.
- Commercial packaging and licensing (private MCP as the paid asset, one license key, what "open" covers): operator, 2026-12-18, "make it work first, business later"; a separate effort ([Orchestrator floor score and effort level](20-orchestrator-floor-and-effort.md)).
