# open-agent2mind — Product Requirements (draft r2, 2026-12-07)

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
| **1** | Read-only desktop client in the operator's design ([desktop design](desktop-design-2026-12-06.md)): theme and window shell, Dashboard, Fleet, Providers, Projects, Tooling, Settings (orchestrators), plus the Work views (Runs, Plans, Assessments, Coordination) | [Phase-1 scope](../wayfinder/open-agent2mind/04-phase1-client-scope.md) (closed); auth **OPEN** ([05](../wayfinder/open-agent2mind/05-remote-access-auth.md)); layout **OPEN** ([08](../wayfinder/open-agent2mind/08-client-layout-prototype.md)) |
| **1b** | Architecture graph and the Dashboard Map (GPUI `canvas`, hand-drawn) | Phase 1 shell; Map also needs fleet-geo-mcp lane and residency fixes |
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
- R12. **Work views (Runs, Plans, Assessments, Coordination):** four read-only destinations in a "Work" sidebar group, built in Phase 1
  (merged 2026-12-06). Plans and Assessments are master-detail; Coordination is the inbox list; Runs puts the log of the selected run
  under the runs table. They read the same theme tokens as every other screen.
- R13. **Alerts:** in-app Notification for new `/api/notices` entries. No Windows toasts until packaging exists.
- R14. Layout: persistent sidebar, status bar with the connection indicator, resizable master-detail views, no DockArea in Phase 1.
  Superseded in part by R18: the sidebar's main group follows the operator's design; the Work group (R12) sits below it.

### 5.3b Operator design (decided 2026-12-06)
Source: [`desktop-design-2026-12-06.md`](desktop-design-2026-12-06.md) and its design canvas. It defines seven screens and one Apply sheet in
one dark theme. Phase 1 builds every screen **read-only**; any control that writes is omitted or shown disabled with a tooltip naming the
dashboard or CLI path, never faked.
- R18. **Window shell:** title bar (app mark, server picker, search, drift warning chip, window controls), sidebar (Dashboard, Fleet,
  Providers, Projects, Tooling, Architecture; Work group; coordinators Claude, Hermes, JEV with state; Settings; connection card), status
  bar (live indicator, last event, strategy saved time, version). One shared sidebar component; selection is a filled background.
- R19. **Theme:** the spec's token table is installed once in the gpui-kit theme (`app/src/theme.rs`); screens read roles from
  `cx.theme()` and never use raw colours. `app.live` (teal) is the only glow and means work running now. Dark only.
- R20. **Dashboard:** summary strip (Running, Queued, Merged today, Held at gate, Reassigned), Fleet pulse with a Timeline view (one row per agent,
  bars by result, now line), Needs attention cards, Recent dispatches from `tasks/ROUTING-LOG.md`. The Map view is Phase 1b.
- R21. **Fleet, Providers, Projects:** list plus detail. Fleet (status, lane, model, provider, merged in 7 days; filters; detail with model, flags,
  provider order, exact command, last dispatches). Providers (state, model counts, endpoint, masked key and fingerprint, bound agents; Routing matrix
  tab). Projects (orchestrator, workers, documents S/I/L/G, lanes, in Apply). Verify, Save, Test connection, Replace key, Assign worker, Check with JEV and
  the other writes are Phase 3.
- R22. **Tooling and Settings:** Tooling tables (project tools; TokenEconomizer by agent), read-only. Settings shows Orchestrators (profiles, ordered
  rules, a client-side Try it that evaluates the rules without saving); other sections follow when their data routes are read.
- R23. **Architecture graph (Phase 1b):** drawn on a GPUI `canvas`: coordinators, lanes, agents, providers; live dispatches animate; node details on click.
- R24. **Apply sheet (Phase 3):** shows every line to be written before anything is, backed up first. It needs a scoped token; Phase 1 does not build it.
  The drift chip and Needs attention cards link to the web dashboard's Apply until then.
- R25. **Read routes added to R7:** `/api/providers`, `/api/projects/audit`, `/api/tooling`, `/api/strategy`, `/api/roles/orchestrator-profiles`.
  GET only; each route's response shape is taken from the agent2mind source and fixtures, and its client function is added behind the same
  `AppState` seam (views never call the network).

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
