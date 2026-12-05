# agent2mind API and data-contract inventory

Research for wayfinder ticket `03-agent2mind-api-inventory` (map: `docs/wayfinder/open-agent2mind/MAP.md`).
Date: 2026-12-06. Source: the agent2mind checkout at `/home/orca/projects/agent2mind` (commit `c8666ed`,
release v0.2.0). All `file:line` citations point into that checkout. I read the files only. I did not run
the server or call any endpoint.

## Summary

- **77 HTTP routes** in one hand-written `http.createServer` handler (`src/server.mjs:502-1607`). The
  file has no router: each route is an `if (url.pathname === … && req.method === …)` block. A
  static-file fallback serves `public/` (`src/server.mjs:1596-1603`).
- **Live updates use SSE** (`GET /api/live/stream`), with four event types: `snapshot`, `patch`,
  `connection` and `heartbeat`. The same feed also serves incremental polling at
  `GET /api/live/state?since=<seq>&boot=<bootId>`. The other views poll `/api/state` and a few side
  endpoints on timers.
- **Auth is one shared token** (`A2M_TOKEN`). It is accepted as a Bearer header, a `?token=` query or
  the `a2m` cookie. Without a token, only loopback peers are allowed. The server refuses to bind a
  non-loopback host without a token (`src/server.mjs:64-75, 97-102`).
- **The policy gates (plan lifecycle, assessment, delegation) have no HTTP write surface.** HTTP only
  reads them (`/api/plans`, `/api/assessments`, `/api/coordination`). Writes go through the CLI
  (`node src/cli.mjs …`), the stdio MCP server (`mcp/capabilities.mjs`) and the background
  supervisors. The policy-heavy HTTP writes are the **config-mutation** paths: Apply, the Architect
  and Deploy actions, project lane assignment, role apply and provider apply.
- **Contract files:** `data/strategy.json`, `data/providers.json`, `data/agents.json`, `data/roles.json`,
  `data/capabilities.json`, the per-project `docs/agents/fleet.json` and `tasks/ROUTING-LOG.md`, and
  the JSONL logs under `$AGENT2MIND_STATE` (coordination, plans, assessments, assignments).

## 1. Endpoint table

Legend. **R/W**: R = read only; W = writes state (file, process or remote call with side effects);
R* = read-only HTTP, but it starts a paid or slow external call. **Policy**: `thin` = a pass-through
read or a simple write; `policy` = embeds validation, routing or gate logic that a port must reproduce
exactly. **View**: the dashboard caller (tabs from `public/index.html:126-132`: Dashboard, Fleet,
Providers, Projects, Tooling, Architecture, Settings). I took the view from the calling function's
name and location, so treat it as an inference. "none (agents/CLI)" means no file under `public/`
calls the route.

### 1.1 Coordination, gates and observation (read side)

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 1 | GET | `/api/coordination` | – | `{ok, source, …deriveCoordination(events), projects:{<name>:summary}, warnings, inbox}` | none (agents/CLI) | R | thin (derives handoff stages) | server.mjs:522-529, 321-336 |
| 2 | GET | `/api/assessments` | – | `{ok, enabled, store, supervisor, assessments:[{id,taskId,project,revision,state,requires,summary,updatedAt,stages}]}` (top 50). It is read from the supervisor worker thread | none | R | thin read of the policy store | server.mjs:530-533, 436-445 |
| 3 | GET | `/api/plans` | – | `{ok, store, plans:[planSummary]}` | none | R | thin | server.mjs:534-538 |
| 4 | GET | `/api/plans/:id` | – | `{ok, plan:planSummary}` or 404 | none | R | thin | server.mjs:539-544 |
| 5 | GET | `/api/coordination/inbox` | `?limit` | `{ok, …readCoordinationInbox}` | none | R | thin | server.mjs:545-547 |
| 6 | GET | `/api/notices` | – | `{ok, at, …collectNotices}` (operator notices from the inbox and run failures) | global bell, Fleet pills, Architecture rings (`fetchNotices`, app.js:353-366) | R | thin | server.mjs:548-551 |
| 7 | POST | `/api/notices/dismiss` | `{ids:[12-hex…≤200]}` or `{all:true}` | `{ok, …dismissNotices}` | bell (app.js:515-517) | W `data/notices-state.json` | thin; the **only route with a same-origin check** | server.mjs:552-563 |
| 8 | POST | `/api/hooks/claude` | Claude Code hook payload | `{}` or 400 | none. The caller is `plugin/agent2mind-monitor/scripts/hook.mjs:22` | W (memory only) and pushes to live feeds | thin | server.mjs:564-570 |
| 9 | GET | `/api/claude/sessions` | – | `CLAUDE.summary()` | none | R | thin | server.mjs:571-573 |

### 1.2 Live execution

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 10 | GET | `/api/live/state` | `?source=dispatch\|orca&run=<id>&since=<seq>&boot=<bootId>` | `{kind:'patches', source, bootId, seq, revision, lastSyncAt, messages:[…]}` or `{kind:'snapshot', snapshot:{…, missed}}` | Architecture execution view (`execLiveStateUrl`, app.js:5915-5919) | R | thin (normalization in live-state.mjs) | server.mjs:578-596 |
| 11 | GET | `/api/live/stream` | same query + `Last-Event-ID` header | `text/event-stream`; see §2 | Architecture (`execLiveStreamUrl`, app.js:5921-5925; `EventSource` at app.js:6096-6156) | R | thin | server.mjs:597-639 |
| 12 | GET | `/api/runs?source=orca` | `?run` | `{generatedAt, context, source, …orcaSnapshot}` | Architecture legacy poll (`execPollLegacy`, app.js:6338-6348) | R | thin | server.mjs:894-899 |
| 13 | GET | `/api/runs/orca-output` | `?dispatch&cursor` | worker output chunk | Architecture inspector (app.js:6440-6449) | R | thin | server.mjs:900-903 |
| 14 | GET | `/api/runs` | `?project` | `{generatedAt, context, dispatcher, source, runs:listRuns()}` | Architecture legacy fallback, used only when `/api/live/state` returns 404 | R | thin | server.mjs:904-916 |
| 15 | GET | `/api/runs/log` | `?project&worktree&offset` | log chunk | Architecture inspector (`execReadLogs`, app.js:6411-6424) | R | thin | server.mjs:917-923 |

### 1.3 Fleet state, strategy and Apply

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 16 | any | `/api/state` | `?refresh=1` | `{scan, health, strategy, spend, gate, plan(redacted), openrouter, keys, providers, assignments, summary, capabilities}`. The cache lives 15 s | every tab (`load`, app.js:547-569) | R (writes the `data/capabilities.json` snapshot as a side effect) | thin aggregate, but it is the **main read model** | server.mjs:640-647, 232-284, 169-176 |
| 17 | any | `/api/export` | – | markdown export of strategy and health | Projects "export" link (app.js:10613) | R | thin | server.mjs:1590-1594 |
| 18 | POST | `/api/strategy` | `{strategy}` | `{ok, strategy}` | Projects/Fleet (`persistStrategy`, app.js:9963-9964) | W `data/strategy.json` | thin (`saveStrategy` validates) | server.mjs:718-724 |
| 19 | POST | `/api/plan` | `{strategy?, syncOrca?, updateClaudeMd?}` | redacted plan `{changes…, syncs, syncTarget}` | Preview (app.js:10816) | R (validates in memory) | **policy** (`buildPlan`) | server.mjs:725-739 |
| 20 | POST | `/api/apply` | `{strategy?, confirm, syncOrca?, updateClaudeMd?}` | `{…applyPlan result, plan, privileged, syncs, synced, syncTarget}` | Apply (app.js:10828) | W: env.sh, dotfiles, agent configs, every applied project's `fleet.json` and lane tables, `~/.claude/CLAUDE.md`, the Orca catalog | **policy** (largest write) | server.mjs:740-766 |
| 21 | GET | `/api/capabilities` | `?refresh=1&taskType` | capability matrix + `recommendation` | none (the MCP reads the snapshot file instead) | R | policy-ish (recommendations) | server.mjs:708-717 |
| 22 | GET | `/api/capabilities/profiles` | `?version&project` | `{ok, enabled, status, snapshot}` | global 60 s poll (`fetchCapabilities`, app.js:285-334) | R | thin | server.mjs:648-655 |
| 23 | GET | `/api/capabilities/validate-assignment` | `?agent&projects&model&catalogModel&jev=1` | `{ok, results:[{verdict,checks,blockers}], model, jev?}` | Projects lane dropdown (`public/assign-validation.js:25-27`) | R* (`jev=1` makes a paid JEV call) | **policy** (`validateAssignment` + JEV) | server.mjs:658-680 |
| 24 | GET | `/api/capabilities/advise` | `?project&taskType&tools&minContext&vision&maxInputPricePerM` | advisory worker ranking | none | R | policy (advisory) | server.mjs:682-691 |
| 25 | GET | `/api/capabilities/profiles/check` | `?version&worker&tools` | catalog-consistency checks | none (JEV) | R | policy | server.mjs:693-700 |
| 26 | POST | `/api/capabilities/profiles/refresh` | – | registry pass result; 429 on cooldown | none | W capability snapshots | thin | server.mjs:701-707 |

### 1.4 Projects

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 27 | GET | `/api/projects/icon` | `?name` | image bytes (sandboxed CSP) | project lists (app.js:615-618) | R | thin | server.mjs:842-854 |
| 28 | POST | `/api/projects/agents` | `{projects, agent, action, model, apply?}` | `{ok, projects, warnings, strategy, applied?}` | Projects lane add/remove (app.js:10643) | W strategy; with `apply:true`, the touched `fleet.json` files and goose config | **policy** (`assignProjectAgents`, partial Apply) | server.mjs:855-881 |
| 29 | GET | `/api/projects/:name/context` | – | `{facts, lint}` | Projects docs panel (`openDocs`, app.js:9810-9820) | R | thin | server.mjs:882-892 |
| 30 | GET | `/api/projects/:name/activity` | – | `projectActivityAsync` (routing rows, runs) | Projects diagram (5 s poll, app.js:9690-9707); Architecture (12 s poll, app.js:4682-4722) | R | thin | server.mjs:924-932 |
| 31 | GET | `/api/projects/audit` | `?refresh=1` | `{ok, at, projects:{<name>:auditEntry}}` | Projects lane health (`fetchLaneAudit`, app.js:1869-1881) | R | policy-ish (fleet audit) | server.mjs:933-939, 109-123 |
| 32 | GET | `/api/projects/:name/fleet` | – | `{ok, file, manifest:<fleet.json>}`; 404 or 422 when the file is missing or has no lanes | Projects diagram (`openDiagram`, app.js:9709-9721) | R | thin | server.mjs:940-954 |
| 33 | POST | `/api/projects/:name/architect` | `{controllerModel, mode:'layout'\|'generator', apply?, plan?, taskType?}` | `{ok, plan, routing, source, mode, …}`; with apply: `{applied, written}` | Architecture (`generateProjectPlan`/`applyProjectPlan`, app.js:8585-8626) | R* (LLM planner) / W (apply: strategy + full Apply) | **policy** (`planProject`, `validatePlan` routing gate) | server.mjs:955-996 |
| 34 | POST | `/api/projects/:name/deploy` | `{plan, controllerModel, taskType?}` | `{ok, applied, deployed, routing, written}` | Architecture Deploy (`deployProjectPlan`, app.js:8650-8665) | W strategy + Apply + **starts Orca workers** (`deployToOrca`) | **policy** | server.mjs:997-1028 |
| 35 | POST | `/api/routing/check` | `{project, plan, taskType?}` | `validatePlan` result | none | R | **policy** | server.mjs:1029-1039 |
| 36 | POST | `/api/projects/rescan` | `{projects:[…≤50], apply?}` | `{ok, applied, results:[{project, plan, written?}]}` | Projects "Rescan docs" (app.js:9867-9887) | W project docs (docs only) | thin | server.mjs:1135-1166 |
| 37 | POST | `/api/bootstrap` | `{project, apply?}` | `{applied, plan, …}` | none (the CLI `bootstrap` command does the same) | W project files | thin | server.mjs:1167-1180 |
| 38 | POST | `/api/scaffold` | `{name, stack, root?, git?, lanes?}` | `{ok, …, stacks}` | Projects "new project" (app.js:10084) | W new repo + strategy | thin | server.mjs:1123-1132 |

### 1.5 Agents, tooling and keys

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 39 | POST | `/api/agents/discover` | `{apply?, ids?}` | `{candidates, added, errors, research}` | Fleet "Scan & register" (app.js:10209-10239) | W `data/agents.json` | thin (plus research) | server.mjs:1181-1211 |
| 40 | POST | `/api/agents` | agent spec, or `{action:'remove', id}` | `{ok, added\|removed, agents}` | Fleet / new agent (app.js:10095, 10757) | W agents.json + strategy | thin | server.mjs:1212-1228 |
| 41 | POST | `/api/agents/:id/verify` | `{live?}` | verify result (a live run takes up to 2 min, in a worker thread) | Fleet verify (`openVerify`, app.js:10447-10457) | R / W (live: records the headless test) | thin | server.mjs:1229-1259, 216-230 |
| 42 | POST | `/api/agents/probe` | `{bin}` | `probeBin` | Fleet (app.js:10792) | R | thin | server.mjs:1260-1263 |
| 43 | GET | `/api/third-party` | – | tools and licences | Tooling consent (app.js:10278-10288) | R | thin | server.mjs:1040-1042 |
| 44 | GET | `/api/tools` | `?project&agent` | `{project, agent, tools:[…, override, installEvidence]}` | Tooling gallery (app.js:2072-2081) | R | thin | server.mjs:1043-1073 |
| 45 | POST | `/api/tools/override` | `{project, agent, tool, enabled:bool\|null}` | same as 44 | Tooling gallery (app.js:2100) | W `$STATE/tools.json` | thin | same |
| 46 | POST | `/api/tooling` | `{project\|'all', apply?, acceptThirdParty, mcp?}` | `{ok, results:[{commands…}], mcp}`; 428 without consent | Tooling (`runTooling`, app.js:10321-10325) | W: **runs install commands**, registers MCP servers in agent configs | policy-ish (consent gate) | server.mjs:1074-1122 |
| 47 | GET | `/api/keys/aa` | – | `{ok, key:info}` | Settings/Fleet (app.js:10777) | R | thin | server.mjs:1264-1266 |
| 48 | POST | `/api/keys/aa` | `{key, test?}` or `{action:'remove'}` | `{ok, saved, test, key}` | same (app.js:10786) | W `$STATE/aa.key` (secret) | thin | server.mjs:1267-1288 |
| 49 | POST | `/api/openrouter/key` | `{key}` or `{action:'remove'}` | `{ok, key, credits}` | Fleet (app.js:10764-10771) | W `$STATE/openrouter.key` (secret) | thin | server.mjs:1289-1298 |
| 50 | POST | `/api/openrouter/refresh` | – | `{models, credits}` | Fleet (app.js:10800) | W caches | thin | server.mjs:1299-1306 |

### 1.6 Roles (Settings → AI Models & Agent Roles, `public/roles.js`)

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 51 | GET | `/api/roles` | – | `{ok, roles, defaults, rolesConfigured, providers:[{id,kind,label,endpoint,models}], reviewerPolicies}` | Settings (roles.js:679-681) | R | thin | server.mjs:768-775 |
| 52 | POST | `/api/roles/save` | `{roles}` | `{ok, roles, backup}` | Settings (roles.js:709-722) | W `data/roles.json` | thin | server.mjs:776-780 |
| 53 | POST | `/api/roles/test` | `{roleId, config}` | connection test result | Settings (roles.js:761-797) | R* (live model call) | thin | server.mjs:781-787 |
| 54 | POST | `/api/roles/apply` | `{roleId, provider, model, reasoningEffort?, fallback?}` | `{ok, roleId, provider, model, before}`; 400 `blocked` | Settings (roles.js:823-830) | W the role runtime's config file (for example the Claude model) or `roles.json` | **policy** (`validateRoleAssignment`) | server.mjs:788-817 |
| 55 | GET | `/api/roles/backups` | – | `{ok, backups}` | Settings (roles.js:856) | R | thin | server.mjs:818-820 |
| 56 | POST | `/api/roles/restore` | `{backup}` | restore result | Settings (roles.js:852-860) | W roles.json | thin | server.mjs:821-825 |
| 57 | GET | `/api/roles/capabilities` | `?role&provider&model` | `{ok, roleId, maxFallback, …}` | Settings picker (roles.js:542-545) | R | policy-ish (runtime support table) | server.mjs:828-834 |
| 58 | GET | `/api/roles/usage` | `?limit` | `{ok, usage}` | none | R | thin | server.mjs:835-837 |

### 1.7 Providers (Providers tab; also the Fleet modals)

`PR.providerRouteId(pathname, suffix)` matches `/api/providers/<id>/<suffix>` (`src/provider-registry.mjs:309-316`).

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 59 | GET | `/api/setup` | – | `{ok, …providers state, providers[+agents,credentials], models, targets, bindings, geo, capabilities, summary}` | Providers catalog (`loadProviderCatalog`, app.js:11789-11792) | R | thin aggregate | server.mjs:1308-1330 |
| 60 | GET | `/api/geo` | – | geo snapshot | none (`/api/setup` embeds it) | R | thin | same |
| 61 | POST | `/api/providers/plan` | – (client targets are ignored) | `{targets:[{target, changes:[{file,agent}], skipped}], pending, findings}`. No file text is returned | Providers operation button (app.js:12016-12021) | R | **policy** (`PA.plan`) | server.mjs:1331-1349 |
| 62 | POST | `/api/providers/apply` | `{confirm:true}` | apply result; 409 if findings | same | W agent configs and credentials wiring | **policy** | server.mjs:1350-1354 |
| 63 | POST | `/api/providers/verify` | `{agent}` | verification | same | R* | thin | server.mjs:1337-1341 |
| 64 | GET | `/api/providers` | – | `{ok, …providerState}` | none directly; the data reaches the UI through `/api/state` | R | thin | server.mjs:1356-1358 |
| 65 | POST | `/api/providers/:id/compatible-agents` | `{research?, jev?}` | `{ok, provider, agents:[{agent, supported, ready, dispatchable, currentProvider…}], jev}` | Fleet "assign provider" modal (app.js:1504-1528) | R* (Context7 research / JEV) | **policy** (`canBind`, JEV) | server.mjs:1359-1400 |
| 66 | POST | `/api/providers/assign-batch` | `{providerId, assignments:[{agent,model,fallback}], applyNow?}` | `{ok, providerId, bound, applied, providers}` | Providers (app.js:12105) | W strategy + Apply + creates dotfiles | **policy** (validates the whole batch, then applies) | server.mjs:1401-1438 |
| 67 | POST | `/api/providers/:id/discover` | `{provider?}` | `{ok, models, provider, providers}` | Providers (app.js:1540, 11119) | W providers.json | thin | server.mjs:1439-1455 |
| 68 | POST | `/api/providers/validate` | `{provider, key?, method?}` | `{…validation, models, discovery}` | provider form (app.js:10997) | R* | policy-ish | server.mjs:1456-1469 |
| 69 | POST | `/api/providers/discover` | `{provider, key}` | `{ok, models}` | provider form (app.js:11022) | R* | thin | server.mjs:1470-1479 |
| 70 | POST | `/api/providers` | `{action:'add'\|'update'\|'remove'\|'bind', …}`; remove needs `confirm == id` | `{ok, provider\|bound\|providers, providers}` | Providers + Fleet (app.js:1487, 1510, 10731-10736, 11066, 11135, 11187) | W providers.json, key vault, strategy | thin | server.mjs:1480-1515 |
| 71 | POST | `/api/providers/:id/key` | `{key, test?, force?}` or `{action:'remove'}` | `{ok, saved, test, key:info}` | Providers (app.js:11098-11102, 11197) | W key vault (600) | thin (Tencent: no probe) | server.mjs:1516-1546 |
| 72 | POST | `/api/providers/:id/test` | `{provider?}` | `{ok, test, key}` | Providers (app.js:11083) | W validation field | thin | server.mjs:1547-1557 |

### 1.8 Service and admin

| # | Method | Path | Request | Response | View | R/W | Policy | Cite |
|---|---|---|---|---|---|---|---|---|
| 73 | GET | `/api/service` | – | `{ok, …serviceStatus, setup}` | header service badge/modal (app.js:859-923) | R | thin | server.mjs:1558-1560 |
| 74 | POST | `/api/service/restart` | – | restart request; 412 if no trigger | service modal (app.js:897-904) | W restart-request file | thin | server.mjs:1574-1589 |
| 75 | GET | `/api/version` | – | `{ok, …build, label}` | header (`loadBuild`, app.js:10917-10919) | R | thin | server.mjs:1561-1564 |
| 76 | GET | `/api/admin/actions` | – | `{ok, account, hermesHome, actions}` | Settings admin (app.js:828-832) | R | thin | server.mjs:1565-1567 |
| 77 | POST | `/api/admin/run` | `{action, confirm, previewToken}` (no other field is read) | action output | Settings admin (app.js:838-847) | W allowlisted admin actions | policy-ish (allowlist + preview token) | server.mjs:1568-1573 |

Other things the handler serves: `GET /*` static files from `public/` (server.mjs:1596-1603); the
token login page, sent with status 401 (server.mjs:88-95, 509-512); and a `?token=` → cookie 302
redirect (server.mjs:513-518).

## 2. Live-update mechanism

**Transport.** SSE at `GET /api/live/stream?source=dispatch|orca[&run=<id>]` (server.mjs:597-639).
The server sends `retry: 1500` first, then a `snapshot` event before it subscribes the client, so a
client never gets a patch without a base (server.mjs:616-628). The `id:` of an event is its feed
`seq`. On reconnect, the `Last-Event-ID` header is turned into a `missed` range (server.mjs:619-622).

**Feeds.** There is one feed per `source|run` key, at most 8, and only idle feeds are evicted
(server.mjs:393-418). A feed polls its collector only while it has subscribers: every 1 s for
`dispatch`, every 2 s for `orca`, with a 15 s heartbeat (server.mjs:406-414). The backoff on failures
is exponential and capped at 30 s (live-state.mjs:834-849). The `dispatch` collector merges the
agent-dispatch worktree status files, live interactive agent processes, the coordination record and
the Claude Code sessions (server.mjs:347-369). The `orca` collector reads the Orca run snapshot
(server.mjs:370-392).

**Ordering.** Every authoritative change raises `seq`, and `revision` grows only when state changes.
Each feed has a `bootId` (a random UUID for each process). The feed keeps a replay ring of 200
messages (live-state.mjs:627-666).

**Event types** (live-state.mjs; server.mjs:623-628):

| SSE event | Payload | Cite |
|---|---|---|
| `snapshot` | `{type, seq, revision, snapshot}`. The snapshot is `{schemaVersion:1, kind, source, bootId, revision, seq, generatedAt, lastSyncAt, stale, connection, scope:{project,runId,scopeKind}, context, dispatcher, orca, run, tasks[], agents[], coordination, gates[], review, counts, events:[], missed}`. The feed also sends one with `reason:'reconnected'` after the source recovers | live-state.mjs:598-625, 737-751 |
| `patch` | `{type, source, bootId, seq, revision, at, lastSyncAt, tasks:[changed], removed:[ids], agents, review, counts, coordination?, connection}` | live-state.mjs:757-777 |
| `connection` | `{type, source, bootId, seq, revision, at, lastSyncAt, connection, stale:true, detail}`. The state becomes `reconnecting` after a source read fails, then `disconnected` after 3 failures | live-state.mjs:778-803 |
| `heartbeat` | `{type, at, revision, seq, connection, lastSyncAt, stale}`. It has no `id`, and it does not mean any task progressed | live-state.mjs:851-861 |

**Task record schema** (one per task): `id, source:'live', sourceKind, project, projectScope, runId,
worktree, dispatch, agent, label, taskType, category, lifecycle, state, stageLabel, stageTone, active,
terminal, accepted, verification, review, attempt, attemptId, attempts[≤20], assignedAt, startedAt,
endedAt, exit, commits, reason, dependsOn, statusRaw, uncertain, tool, log, output, updatedAt, stale`
(live-state.mjs:130-179). The lifecycle vocabulary is `queued, verifying_assignment, dispatching,
running, waiting, blocked, verifying, awaiting_review, awaiting_orchestrator, awaiting_human,
cancelling, completed, failed, cancelled, unknown` (docs/LIVE-SYNC.md:96-98; live-state.mjs:23-43).
`public/live-store.js:23-55` duplicates it, and `test/live-store.test.mjs` fails if the two copies
drift (docs/LIVE-SYNC.md:9-10).

**Polling paths on the same feed** (docs/LIVE-SYNC.md:30-36; app.js:5899-5903):

- incremental `GET /api/live/state?since=<seq>&boot=<bootId>`. It returns `kind:'patches'` when the
  ring holds an unbroken run from `since+1`, otherwise `kind:'snapshot'` (server.mjs:585-595;
  `patchesAfter`, live-state.mjs:812-824);
- stream reconciliation every 10 s;
- a fallback poll at 1.5 s when active, 4 s when idle and 10 s when the page is hidden, with
  backoff up to 20 s;
- the legacy `/api/runs`, used only when `/api/live/state` returns 404.

The client treats a gap in `seq` as a reason to resync from a snapshot, and a new `bootId` as a
backend restart (docs/LIVE-SYNC.md:125-137).

**Coordination events** ride inside the feed's `coordination` field. Their types are
`objective.submitted, hermes.acknowledged, jev.check.requested/completed/failed,
assignment.authorized, dispatch.requested/acknowledged, result.reported`, plus decision and supervisor
notices (docs/LIVE-SYNC.md:49-56; `COORDINATION_TYPES`, live-store.js:49).

**Other views poll on timers; they have no push.**

| What | Interval | Cite |
|---|---|---|
| `/api/state` | on every load or action, with a 15 s server-side cache | app.js:547-569; server.mjs:169-176 |
| `/api/capabilities/profiles` and `/api/notices` | 60 s | app.js:323-326 |
| `/api/projects/:name/activity` (Architecture) | 12 s | app.js:4722 |
| `/api/projects/:name/activity` (Projects diagram) | 5 s | app.js:9707 |

## 3. Auth and remote access

| Situation | Behaviour | Cite |
|---|---|---|
| `HOST` loopback, no `A2M_TOKEN` | Only loopback peers are allowed (`127.0.0.1`, `::1`, `::ffff:127.0.0.1`); any other peer gets 401 | server.mjs:67-71 |
| `HOST` not loopback, no token | The process exits with code 2 at startup | server.mjs:98-102 |
| Token set | The request needs `Authorization: Bearer <t>`, `?token=<t>`, or the cookie `a2m=<t>`. Loopback peers need it too | server.mjs:72-74, 97 |
| `?token=` correct | The server answers 302 with `Set-Cookie: a2m=…; HttpOnly; SameSite=Strict; Path=/` and strips the token from the URL | server.mjs:513-518 |
| Every response | `cache-control: no-store`, `x-frame-options: SAMEORIGIN`, `referrer-policy: no-referrer` | server.mjs:504-507 |

Remote options (docs/REMOTE.md):

1. SSH tunnel to a loopback instance (§1).
2. Tailscale Serve in front of loopback (§2).
3. A direct tailnet bind with a token (§3).
4. The systemd unit: it binds `100.91.241.104:7317` with the token from `/etc/agent2mind.env`, fronted
   by Tailscale Serve at `:8444` (§4–5). This is the live production shape.

Findings that matter for a desktop client and the Rust core:

- **There is one shared secret.** The server has no per-user or per-client identity, no scopes and
  no read-only token. Any holder of the token can call Apply, Deploy, the key routes and admin run.
  A desktop client needs the same token, sent as a Bearer header. SSE through `EventSource` cannot
  set headers, but a native client can.
- **Cross-site request forgery exposure in no-token mode.** `body()` parses JSON whatever the
  content-type is (server.mjs:306), and only `/api/notices/dismiss` checks `Origin`
  (server.mjs:553-554). With a loopback bind and no token, a browser page on the same machine could
  send "simple" cross-origin POSTs. The cookie is `SameSite=Strict`, so token mode is protected. The
  Rust core should require a token, check `Origin` or `content-type`, or both.
- **The docs and the code disagree on one header.** docs/REMOTE.md:117 says `x-frame-options: DENY`;
  the code sends `SAMEORIGIN`, because the Architecture tab embeds `/characters/*-loop.html`
  (server.mjs:505-506).
- **A separate A2A gateway exists** (`bin/a2a-gateway.mjs`, default port 7318 from
  `src/install-service.mjs:13`). It uses per-caller tokens and an audit log
  (`src/a2a-auth.mjs`), serves `/.well-known/agent-card.json` (src/a2a-gateway.mjs:9), and refuses a
  non-loopback bind without an enabled caller (bin/a2a-gateway.mjs:31-35). It is the only per-caller
  auth model in the codebase. Its pilot (adk-pilot) was retired on 2026-12-05, but the code is kept.
- **The Orca plugin's 7417 instance** is a second dashboard process (a user unit). Its HTTP consumer
  lives outside this repository, so I did not inventory it. `tools/live-demo.mjs:220` also uses port
  7417 for a disposable fixture.

## 4. MCP surface (not HTTP)

`mcp/capabilities.mjs` is a **stdio JSON-RPC** server (`initialize`, `tools/list`, `tools/call`;
mcp/capabilities.mjs:705-726). It **imports the `src/` modules in-process**; it does not call the HTTP
API (mcp/capabilities.mjs:1-11). It reads `data/capabilities.json`, the snapshot that the HTTP server
writes on each state build (mcp/capabilities.mjs:13-16; server.mjs:276-277; capabilities.mjs:293-298).
It also reads the caller's `docs/agents/fleet.json` (mcp/capabilities.mjs:57).

It has 13 tools: `fleet_capabilities` (89), `recommend_model` (104), `model_feedback` (123),
`report_capability` (136), `jev_check_decision` (154), `assessment_submit` (174),
`assessment_state` (190), `assessment_failure` (203), `assessment_decide` (221),
`a2a_proposal_decide` (239), `coordination_record` (255), `coordination_state` (283),
`coordination_inbox` (296).

**This is where the gate writes live.** `assessment_submit`, `assessment_failure` and
`assessment_decide` go to `createAssessor` (src/assessment.mjs:1076). `coordination_record` goes to
`recordCoordination` (src/coordination.mjs:181). The JEV check goes to `checkDecision`
(src/jev.mjs:82). The plan lifecycle (`src/plan.mjs`, `dispatchGate` at :856) is driven by the
`workplan` CLI and the assessment supervisor. Implication for porting: a Rust core that replaces the
HTTP server alone does **not** take over the gates. The MCP server and the CLI write the same files
directly, so a port must either keep their file formats and locking, or move those writers too.

## 5. On-disk contract files

`DATA_DIR` is `<repo>/data` in a git checkout, or `$AGENT2MIND_STATE/data` when installed from npm
(`AGENT2MIND_DATA` overrides both). `STATE_DIR` is `$AGENT2MIND_STATE` or `~/.config/agent2mind`
(src/paths.mjs:9-20).

| File | Tracked? | Contents | Writers | Readers | Cite |
|---|---|---|---|---|---|
| `data/strategy.json` | yes | `{version, updated, source, policy, agents, projects, prices, notes}`, the operator's decisions | `saveStrategy`, called by `POST /api/strategy`, `/api/apply`, `/api/projects/agents`, architect/deploy, `assign-batch`, providers bind/remove, scaffold, agents remove; the CLI. The write is atomic (tmp + rename), backed up, and keeps the file mode | `loadStrategy` (everything) | strategy.mjs:81, 199-208, 826-845 |
| `data/providers.json` | yes | `{version, updated, providers, models, targets, bindings}` | provider-registry `add/update/removeProvider` (POST `/api/providers*`); atomic, mode 644 | setup, roles, providers | provider-registry.mjs:16, 44-45 |
| `data/agents.json` | yes | the agent roster | `addAgent`/`removeAgent`/`recordHeadlessTest` (agents routes, discover, verify live); atomic with `wx` | scan | agents.mjs:10, 32-34 |
| `data/roles.json` | yes | role → provider/model/effort/fallback | `RC.saveRoles`/`restoreRoleBackup` (roles routes); atomic | roles, role runtime | role-config.mjs:34, 104-105 |
| `data/routing-policy.json` | yes | static routing policy; ships with the code and is read from ROOT | none (hand-edited) | `validatePlan` | paths.mjs:13-14; routing.mjs:12 |
| `data/capacity.json` | yes | capacity overrides | hand-edited | capacity | capacity.mjs:266 |
| `data/capabilities.json` | no (gitignored) | capability matrix snapshot | `writeCapabilitiesSnapshot` on every `buildState` (`/api/state`, the 60 s timer); atomic | the MCP server, the assessment supervisor, the audit schedule | capabilities.mjs:293-298; server.mjs:276-277, 1615 |
| `data/coordination.jsonl` (shared mirror, 644) + `$STATE/coordination.jsonl` (600) + `$STATE/coordination-inbox.jsonl` | no | append-only coordination events and supervisor notices | `recordCoordination` (CLI `coordinate`, MCP `coordination_record`, jev.mjs, bin/agent-project, `assign`); the coordination supervisor | `/api/coordination`, the live feed, notices | coordination.mjs:96-112, 781; LIVE-SYNC.md:89-92 |
| `$STATE/plans.jsonl` | – | versioned plans (append-only) | the plan store (CLI `workplan`, the assessor) | `/api/plans` | plan.mjs:1296-1317 |
| `$STATE/assessments.jsonl` (+ deliveries, policies) | – | assessment jobs | the assessor (MCP, supervisor) | `/api/assessments` | assessment.mjs:283, 414-543, 756 |
| `$STATE/assignments.jsonl` + `data/assignments.jsonl` | – | delegation and exception records | CLI `assign` (delegation.mjs) | `/api/state.assignments` (the Orchestrator banner) | delegation.mjs:584-597, 614; server.mjs:262 |
| `data/notices-state.json` | no | dismissed notice ids | `POST /api/notices/dismiss` | `/api/notices` | notices.mjs:9, 191-192 |
| `data/fleet-audit-state.json`, `data/fleet-audit/` | no | audit schedule state and reports | the audit supervisor | `/api/projects/audit` | audit-schedule.mjs:151, 171 |
| `data/openrouter-*.json`, `data/provider-credits.json` | no | caches | OpenRouter and credit refresh | state | openrouter.mjs:6-7; provider-credit.mjs:10 |
| `$STATE/tools.json` | – | per-project and per-agent tool overrides | `POST /api/tools/override` (backed up, 600, atomic) | `/api/tools` | server.mjs:129, 1058-1071 |
| `$STATE/env.sh` | – | the generated `*_FLAGS` environment that `agent-dispatch` sources | `applyPlan` (`/api/apply` and the partial applies) | `/usr/local/bin/agent-dispatch` | paths.mjs:10 |
| secrets: `$STATE/openrouter.key`, `$STATE/aa.key`, `$STATE/providers/` vault (600) | – | API keys | the key routes | the provider vault | openrouter.mjs:5; strategy.mjs:395 |
| **`<project>/docs/agents/fleet.json`** | in each project | `{schema, source, project, updated, reviewed, policy:{maxConcurrent, maxConcurrentCeiling, onlyCoordinatorDispatches, exclude, laneRule, delegation, recovery, note}, lanes:[{agent, lane, model, ready, dispatchable, enabled, permissions, capabilities, verified, flags, effort, provider, providerFallback, providerModels, fallbackModels, usedHere, caveats, …}], note, runtime}` | `buildPlan`/`applyPlan` (kind `fleet.json`, merged with `mergeFleet`, timestamp-insensitive diff); the CLI `lane --reverify` (writes `model`, `verifiedAt`, `verifiedBy`, drops `staleReason`); scaffold creates it | `/api/projects/:name/fleet`, the MCP `fleet_capabilities`, Hermes, `bin/agent-project`, the lane audit | strategy.mjs:756-766, 849; cli.mjs:176-201; lane.mjs:85-90; scaffold.mjs:29 |
| **`<project>/tasks/ROUTING-LOG.md`** | in each project | append-only lines `date \| agent \| lane \| files \| result \| note`, plus `## [YYYY-MM-DD] op \| title` headings | the lead or Orchestrator by hand (CLAUDE.md workflow); the assessment supervisor's `appendRoutingLog`, which appends only when the file exists (assessment.mjs:1066-1072, 1127); scaffold creates it (scaffold.mjs:179) | `parseRoutingLog` (health.mjs:36): `/api/state` health, activity, ladder, JEV evidence | server.mjs:148-154; jev.mjs:271 |
| `/var/log/jev/gate.jsonl` (`JEV_LOG`) | – | gate-push verdicts | `gate-push` (external) | `gateStats` → `/api/state.gate` | paths.mjs:25; health.mjs:172 |

Every Apply backs up existing files as `*.agent2mind.bak.<ts>` (mode 600). This rule appears in the
review gate in agent2mind's CLAUDE.md and in `backupFile` (src/backup.mjs).

## 6. Thin reads and policy-heavy endpoints (input to porting order)

**Thin reads.** A Phase-1 client can consume these as they are, and a port can re-implement them early:

- live execution: `/api/live/state`, `/api/live/stream`, `/api/runs*`;
- coordination: `/api/coordination[/inbox]`, `/api/notices`, `/api/claude/sessions`;
- gate stores: `/api/plans[/:id]`, `/api/assessments`;
- projects: `/api/projects/:name/{fleet,context,activity}`, `/api/projects/icon`;
- system: `/api/version`, `/api/service`, `/api/third-party`, `/api/tools`, `/api/roles`,
  `/api/roles/backups`, `/api/roles/usage`, `/api/providers`, `/api/geo`, `/api/capabilities/profiles`.

`/api/state` is a thin aggregate, but it is the most expensive: a full machine scan, a spend worker
and the capabilities build. It is also the de facto read model of every tab.

**Policy-heavy.** Port these last, or keep proxying them to Node. They are ranked by risk: what they
write, plus how much logic they embed.

1. `POST /api/apply` (#20): `buildPlan` + `applyPlan`. It rewrites env.sh, dotfiles, agent configs,
   every applied project's `fleet.json` and lane tables, CLAUDE.md and the Orca catalog. It also
   prunes removed lanes from the strategy.
2. `POST /api/projects/:name/deploy` (#34): the routing gate (`validatePlan`), then strategy save,
   full Apply, then **it starts Orca workers** (`deployToOrca`).
3. `POST /api/projects/:name/architect` (#33): the LLM planner (`planProject`), the routing gate and
   an optional full Apply.
4. `POST /api/projects/agents` (#28): `assignProjectAgents` validation and a partial Apply of
   `fleet.json` and goose config.
5. `POST /api/providers/assign-batch` (#66) and `POST /api/providers/apply` (#62): binding validation,
   `PA.plan` findings gate, Apply, and creation of login dotfiles.
6. `POST /api/roles/apply` (#54): `validateRoleAssignment` (provider, model, effort, fallback against
   runtime support), then a write to the runtime's config file.
7. `GET /api/capabilities/validate-assignment` (#23) and `POST /api/providers/:id/compatible-agents`
   (#65): assignment validation and optional **paid JEV calls** (`checkDecision`).
8. `POST /api/tooling` (#46): the third-party consent gate (428), then it runs install commands and
   registers MCP servers.
9. `POST /api/routing/check` (#35), `POST /api/plan` (#19), `/api/capabilities/advise` (#24),
   `/api/capabilities/profiles/check` (#25): the routing and capability policy, read-only.
10. `POST /api/admin/run` (#77): the allowlist + preview-token protocol.

**The gates themselves are not reachable over HTTP.** The plan lifecycle and dispatch gate
(`src/plan.mjs`), the assessment supervisor (`src/assessment.mjs`), the delegation gate
(`src/delegation.mjs`) and the coordination supervisor run in the dashboard's supervisor worker
thread (server.mjs:422-487), in the CLI and in the stdio MCP server. HTTP only reads them back. This
supports the map's staging idea. A Phase-1 desktop client can show the gates by polling `/api/plans`,
`/api/assessments` and `/api/coordination`, and by reading the live feed's `coordination` field. Moving
the gates into Rust is a separate decision from porting the HTTP API: it needs the MCP server, the
CLI and the supervisors to write through the new core (see the map's "Coordinators in the Rust core"
open item).

## Sources

All sources are local files in `/home/orca/projects/agent2mind` at commit `c8666ed`: `src/server.mjs`,
`src/live-state.mjs`, `public/live-store.js`, `public/app.js`, `public/roles.js`,
`public/assign-validation.js`, `public/index.html`, `docs/LIVE-SYNC.md`, `docs/REMOTE.md`,
`mcp/capabilities.mjs`, `src/paths.mjs`, `src/strategy.mjs`, `src/provider-registry.mjs`,
`src/coordination.mjs`, `src/plan.mjs`, `src/assessment.mjs`, `src/delegation.mjs`, `src/cli.mjs`,
`src/health.mjs`, `bin/a2a-gateway.mjs`, `plugin/agent2mind-monitor/scripts/hook.mjs`, `.gitignore`.
