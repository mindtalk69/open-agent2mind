# open-agent2mind — Product Requirements (draft r1, 2026-12-06)

Status: **draft**. Built from the closed tickets on the [wayfinder map](../wayfinder/open-agent2mind/MAP.md).
Sections that depend on an open ticket are marked **OPEN** with a link to that ticket. Each one gets filled in
when its ticket closes. Domain words follow [`CONTEXT.md`](../../CONTEXT.md).

## 1. Problem

agent2mind observes and coordinates a Fleet of CLI coding agents through a Node service and a web dashboard on
mlk-server. The operator wants:

1. a fast native desktop client on their workstation, and
2. a Rust core that eventually replaces the Node service, with every Dispatch running inside an OpenShell sandbox
   instead of a bare worktree process.

## 2. Users

- **Operator** (primary): one person on a Windows workstation who watches runs, the Fleet and plans, and approves
  decisions.
- **Coordinators** (Claude, Hermes, JEV): they consume the same data and contracts, but they are never workers and
  never use the desktop client.

## 3. Goals and non-goals

**Goals**
- G1. Phase 1: a read-only native desktop client for live runs, the Fleet and the policy state, running against
  the existing agent2mind API.
- G2. Phase 2: every Dispatch executes in an OpenShell sandbox, and credentials never leave the vault.
- G3. Phase 3: backend modules port to Rust one at a time. Node stays authoritative until cutover.
- G0. **End state: feature parity with the agent2mind web dashboard** (operator decision 2026-12-06), including
  write functions (Apply, deploy, providers, agents, strategy) and the Architecture graph. It is reached in phases:
  read-only first, writes only after scoped tokens exist (Phase 3, tickets 05 and 07). Every phase below is a step
  toward G0; the web dashboard stays until parity is verified.
- G4. Keep the data-file contracts (`data/strategy.json`, `data/providers.json`, `docs/agents/fleet.json`,
  `tasks/ROUTING-LOG.md`) byte-compatible throughout.

**Non-goals** (from the map's Out of scope list)
- A browser or WASM replacement for the web dashboard, which stays in agent2mind.
- Mobile, terminal or embedded clients.
- Replacing Hermes or JEV with OpenShell's gateway.
- A full backend rewrite before any switch-over.

## 4. Phases

| Phase | Delivers | Depends on |
|---|---|---|
| **1** | Read-only desktop client: Live runs, Fleet, Plans / Assessments / Coordination | [Phase-1 scope](../wayfinder/open-agent2mind/04-phase1-client-scope.md) (closed); auth **OPEN** ([05](../wayfinder/open-agent2mind/05-remote-access-auth.md)); layout **OPEN** ([08](../wayfinder/open-agent2mind/08-client-layout-prototype.md)) |
| **1b** | Architecture graph drawn on a GPUI `canvas` | layout prototype (08) |
| **2** | Dispatch in OpenShell sandboxes | **OPEN** ([06](../wayfinder/open-agent2mind/06-sandbox-execution-model.md), blocked by the [spike](../wayfinder/open-agent2mind/09-openshell-sandbox-spike.md)) |
| **3** | Rust core ports modules and adds a scoped token; desktop writes become possible. Remaining dashboard views (Projects, Providers, Settings, Apply) reach parity here | **OPEN** ([07](../wayfinder/open-agent2mind/07-backend-porting-strategy.md)); cutover criteria still in fog |

## 5. Phase 1 requirements

### 5.1 Platform and build
- R1. Ships as a **native Windows** app (Windows 10 or later, MSVC, VS 2022 C++ build tools and a Windows SDK,
  CMake, Rust ≥ 1.100). gpui-pre 0.3.15 uses std features stabilized in 1.100 (`trim_prefix_suffix`);
  GPUI tracks the latest stable Rust, so each gpui-kit upgrade may raise this again.
- R2. **Development and worker builds run on Linux (mlk-server).** Behaviour and render tests run there with
  lavapipe. A `windows-latest` CI job must compile the app. The operator smoke-tests from
  `C:\DEV\open-agent2mind` at each milestone.
- R3. Pin `gpui-kit` with `=0.12.0`, and through it `gpui-pre =0.3.15`. Upgrades are deliberate tasks.
  The UI framework is gpui-kit only. nsh (nsh.dev/docs) is a design reference, not a dependency: no
  `nsh-*` crates and no nsh backend (operator decision, 2026-12-06).
- R4. Check gpui-kit's LICENSE before distributing any binary.

### 5.2 Data access
- R5. Use reqwest for HTTP. GPUI's default HTTP client fails every request.
- R6. **Live feed:** consume `GET /api/live/stream` (SSE) with the events `snapshot`, `patch`, `connection` and
  `heartbeat`. Track `seq`, `revision` and `bootId`. On reconnect, send `Last-Event-ID`. When `bootId`
  changes, or the server answers `kind:'snapshot'`, replace local state instead of patching it. Fall back to
  `GET /api/live/state?since=<seq>&boot=<bootId>` polling when the stream is down.
- R7. **Thin reads**, all GET:
  - `/api/state`: the Fleet aggregate. It is expensive, so poll it at most every 15 s.
  - `/api/plans` and `/api/plans/:id`
  - `/api/assessments`
  - `/api/coordination` and `/api/coordination/inbox`
  - `/api/notices`
  - `/api/runs/log` and `/api/runs/orca-output`, for the log viewer
  - `/api/projects/:name/fleet`
  - `/api/version`
- R8. **Strictly read-only.** The client never calls a non-GET route. Every write stays in the web dashboard and
  the CLI until a scoped token exists (Phase 3).
- R9. Auth sends `Authorization: Bearer <A2M_TOKEN>`. **OPEN:** transport and token storage
  ([05](../wayfinder/open-agent2mind/05-remote-access-auth.md)). Provisional assumption: production's
  existing Tailscale Serve on port 8444 with the token kept in the Windows Credential Manager. Nothing ships
  until ticket 05 confirms or replaces this.

### 5.3 Views
- R10. **Live runs:** active and recent runs from the live feed, with state, agent, lane and elapsed time. A log
  pane uses Editor/VirtualList and appends from `/api/runs/log` by offset. A connection indicator shows live,
  reconnecting or polling.
- R11. **Fleet:** a DataTable of agents (agent, model, lane, ready, busy, provider) from `/api/state`, plus a
  read-only coordinator strip (Claude, Hermes, JEV).
- R12. **Plans, Assessments, Coordination:** three sidebar destinations, read-only. Plans and Assessments are
  master-detail (table plus detail pane): each plan's lifecycle state and revision, each assessment's state and
  stages. Coordination is the inbox list.
- R13. **Alerts:** in-app Notification for new `/api/notices` entries. No Windows toasts until packaging exists.
- R14. Layout: a persistent sidebar with five destinations (Runs, Fleet, Plans, Assessments, Coordination), a
  status bar with the connection indicator, and resizable master-detail views. Runs puts the log of the selected
  run **under** the runs table. No DockArea in Phase 1; it returns when users need to arrange tools. Decided by the
  operator 2026-12-06 ([ticket 08](../wayfinder/open-agent2mind/08-client-layout-prototype.md),
  [UI design](ui-design.md)).

### 5.4 Quality
- R15. SSE handling survives server restarts (a new `bootId`), network drops and workstation sleep.
  Behaviour after sleep is a known unknown that must be tested.
- R16. The log pane appends 10k lines without a visible stall. This is also a known unknown that must be measured.
- R17. Every view model is plain Rust, testable without GPUI. View tests use `gpui_kit::test`.

## 6. Phase 2 outline (OPEN — ticket 06)

Facts known so far ([OpenShell surface](../wayfinder/open-agent2mind/01-openshell-integration-surface.md)):
- Rust SDK lifecycle: create, streaming exec, stop, delete, exit code.
- The worktree needs a bind mount (isolation bypass) with UID 999:988, or a per-Dispatch clone.
- An external credential driver resolves secrets from `~/.config/agent2mind/providers/`.
- Network is deny-by-default with per-binary rules. No git push from inside the sandbox: the coordinator pushes
  after `gate-push`.
- Supervisor logs must be shipped out before the container ends.

Undecided: sandbox per Dispatch or per Lane, where `gate-push` runs, and whether `agent-dispatch` gets wrapped or
replaced.

## 7. Phase 3 outline (OPEN — ticket 07)

- Policy gates are written by the CLI, the supervisors and MCP, not over HTTP. A port keeps the file formats or
  moves those writers too.
- Riskiest write routes, which port last: `/api/apply`, `/projects/:name/deploy`, `/architect`,
  `/projects/agents`, `/providers/assign-batch`, `/providers/apply`, `/roles/apply`, `/tooling`.
- The 187 agent2mind tests are the parity bar.
- Undecided: topology (Rust proxying to Node, or a split by route), porting order, and a single writer for the
  state files.

## 8. Risks

| Risk | Mitigation |
|---|---|
| gpui-kit 0.x breaks on every minor release | Exact pin; upgrades are their own tasks |
| No headless renderer on Windows | Render tests run on Linux with lavapipe; Windows CI only compiles |
| Behaviour of a long-lived SSE stream across sleep | R15 test; polling fallback |
| A single shared token with no scopes | Phase 1 makes GET calls only; writes wait for the Rust core's scoped token |
| No cross-site request protection on agent2mind's loopback mode (found in passing) | Report it to agent2mind; out of scope here |

## 9. Open decisions

| Decision | Ticket | Type |
|---|---|---|
| Desktop-to-server access and token storage | [05](../wayfinder/open-agent2mind/05-remote-access-auth.md) | grilling (operator) |
| Sandbox execution model | [06](../wayfinder/open-agent2mind/06-sandbox-execution-model.md) | grilling, blocked by spike 09 |
| Backend porting order and coexistence | [07](../wayfinder/open-agent2mind/07-backend-porting-strategy.md) | grilling (operator) |
| Client layout | [08](../wayfinder/open-agent2mind/08-client-layout-prototype.md) | prototype (operator reacts) |
| First sandbox on mlk-server | [09](../wayfinder/open-agent2mind/09-openshell-sandbox-spike.md) | task (approved) |
