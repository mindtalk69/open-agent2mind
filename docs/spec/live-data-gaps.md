# Live Data Gaps (`oa2m-live` L3)

Field-by-field mapping between the desktop app's screen models (`app/src/state.rs`, `app/src/model.rs`, `app/src/views/*.rs`) and the real `agent2mind` server (`src/server.mjs`, `src/scan.mjs`, `src/provider-registry.mjs`, `src/projects-audit.mjs`, `src/roles.mjs` / `src/orchestrator-owner.mjs`, `src/live-state.mjs`, `src/notices.mjs`), verified against `http://127.0.0.1:7417` (GET-only).

Status legend:
- `matches`: server sends the field with compatible name/type (minor rename or unwrapping at most).
- `needs-conversion`: server sends the underlying data, but across another shape, route join, enum mapping, or boolean-to-enum conversion.
- `server-lacks`: the server does not send this field on any read-only route.

---

## 1. Screen-by-screen field maps

### 1.1 Fleet (`FleetRow` in `app/src/state.rs`, `app/src/views/fleet.rs`)

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `agent` | `GET /api/state` → `scan.agents[i].id` (or `GET /api/live/state?source=dispatch` → `snapshot.agents[i].id`) | `string` | None | `matches` |
| `model` | `GET /api/state` → `scan.agents[i].model.value` (or `snapshot.agents[i].model`) | `string \| null` | Unwrap `model.value`; `null` → `""` (renders `"—"`) | `needs-conversion` |
| `lane` | `GET /api/state` → `scan.agents[i].lane` or `strategy.agents` (match `id`) `.lane` (or `snapshot.agents[i].lane`) | `string \| null` | `null` → `""` (renders `"—"`) | `needs-conversion` |
| `ready` | `GET /api/state` → `scan.agents[i].ready` (or `snapshot.agents[i].readiness == "ready"`) | `bool` | None from `scan.agents[i].ready` | `matches` |
| `busy` | `GET /api/live/state?source=dispatch` → `snapshot.agents[i].activeTaskIds` / `execution` | `string[]` / `string` | `!activeTaskIds.is_empty()` or `execution == "running"` (absent in `/api/state`) | `needs-conversion` |
| `provider` | `GET /api/state` → `providers.bindings` (match `agent`) `.provider` (or `scan.agents[i].aiProvider`) | `string` | Join `providers.bindings` by `agent`; fallback to `scan.agents[i].aiProvider` or `""` | `needs-conversion` |
| `status` | `GET /api/state` → `summary.drift` + `scan.agents[i].ready` + `providers.bindings` | `string[]` + `bool` | If `agent` in `summary.drift` → `ModelDrift`; else if `!ready` → `NeedsSetup`; else `Ready` | `needs-conversion` |
| `merged_7d` | — (`health.agents[id]` has all-time `dispatches` & `byResult`, no 7-day window) | — | None; leave `None` (renders `"—"`) | `server-lacks` |
| `flags` | `GET /api/state` → `scan.agents[i].observedFlags` / `baseFlags` / `strategy.agents` `.extraFlags` | `string` | Pick non-empty `observedFlags` or `baseFlags`; empty → `None` | `needs-conversion` |
| `command` | — (`scan.agents[i]` has `bin`, `flag`, `observedFlags`, `dispatchVia`, `runTemplate`, not assembled command) | — | Leave `None` (renders `"Not configured"`), unless synthesized | `server-lacks` |
| `provider_order` | `GET /api/state` → `providers.bindings` (match `agent`) `.provider` + `.fallback` | `string` + `string[]` | Prepend `provider` to `fallback` array | `needs-conversion` |

### 1.2 Providers (`ProviderRow` in `app/src/model.rs`, `app/src/views/providers.rs`)

> Note: `GET /api/providers` returns `{ ok, ...state().providers }`, which is the exact same `providers` object embedded in `GET /api/state`.

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `id` | `GET /api/providers` → `providers[i].id` | `string` | None | `matches` |
| `label` | `GET /api/providers` → `providers[i].label` (fallback `kindLabel`) | `string` | Fallback to `kindLabel` if `label` empty | `matches` |
| `key_state` | `GET /api/providers` → `providers[i].validationStatus` & `validation.ok` | `string` & `bool` | `validation.ok == false` → `Rejected`; `validationStatus == "accepted"` → `Accepted`; `"registered"` / `"needs-setup"` / other → `Unknown` | `needs-conversion` |
| `model_count` | `GET /api/providers` → `providers[i].models` | `array` | Compute `models.len()` | `needs-conversion` |
| `endpoint` | `GET /api/providers` → `providers[i].endpoint` | `string \| null` | Empty string → `None` | `matches` |
| `masked_key` | `GET /api/providers` → `providers[i].credential.masked` | `string \| null` | Nested under `credential` | `matches` |
| `key_source` | `GET /api/providers` → `providers[i].credential.source` | `string \| null` | Nested under `credential` | `matches` |
| `fingerprint` | `GET /api/providers` → `providers[i].credential.fingerprint` | `string \| null` | Nested under `credential` | `matches` |
| `last_checked` | `GET /api/providers` → `providers[i].validation.validatedAt` | `string \| null` | Optional nested field; `None` if `validation` absent | `matches` |
| `bound_agents` | `GET /api/providers` → `bindings[]` (`agent`, `provider`, `fallback`) + `GET /api/roles` → `roles[role]` | `object[]` | Match `binding.provider == id` → `"Default"`, `id` in `binding.fallback` → `"Fallback"`, and `roles[role].provider == id` → `"Role"` | `needs-conversion` |
| `models` | `GET /api/providers` → `providers[i].models[j]` + `bindings[].providerModels` | `string \| { id: string, ... }` | Normalize `string` or `{ id }` to `ModelUse.model`; derive `used_by` from `bindings[].providerModels[id]` (e.g. `"<agent> · default"`) or `GET /api/roles` | `needs-conversion` |

### 1.3 Projects (`ProjectRow` in `app/src/model.rs`, `app/src/views/projects.rs`)

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `name` | `GET /api/state` → `scan.projects[i].name` | `string` | None | `matches` |
| `orchestrator` | `GET /api/state` → `scan.projects[i].fleet.policy.orchestrator` (or `strategy.projects[name].policy.orchestrator`) + `GET /api/roles/orchestrator-profiles` → `default` | `string \| undefined` | Fallback to `default` profile name when project policy omits `orchestrator` | `needs-conversion` |
| `workers` | `GET /api/state` → `scan.projects[i].fleetAgents` (or `strategy.projects[name].agents`) | `string[]` | None (`fleetAgents` is `string[]`) | `matches` |
| `docs[0]` (Schema) | `GET /api/state` → `scan.projects[i].docs.fleet` (or `docs.context`) | `bool` | `true` → `DocPresence::Present`, `false` → `Missing` (approximate; `docs` tracks `fleet`, `context`, `ladder`, `policy`, etc.) | `needs-conversion` |
| `docs[1]` (Index) | — (`scan.projects[i].docs` has no `index` key) | — | Default to `DocPresence::Missing` | `server-lacks` |
| `docs[2]` (Log) | `GET /api/state` → `scan.projects[i].docs.log` | `bool` | `true` → `Present`, `false` → `Missing` | `needs-conversion` |
| `docs[3]` (Glossary) | — (`scan.projects[i].docs` has no `glossary` key) | — | Default to `DocPresence::Missing` | `server-lacks` |
| `stale_lanes` | `GET /api/projects/audit` → `projects[name].summary.stale` | `int` | Lookup by `name`; `0` if project has no `fleet.json` or `summary` absent (not in `/api/state`) | `needs-conversion` |
| `has_lanes` | `GET /api/state` → `scan.projects[i].hasFleet` (or `fleet.lanes.length > 0`) | `bool` | Check `hasFleet` and non-empty `fleet.lanes` | `needs-conversion` |
| `in_apply` | `GET /api/state` → `strategy.projects[name].apply` | `bool` | Lookup by `name` in `strategy.projects` map; `false` if absent | `needs-conversion` |

### 1.4 Tooling (`ProjectTooling` & `AgentTooling` in `app/src/model.rs`, `app/src/views/tooling.rs`)

> Note: `GET /api/tooling` returns `404` (`POST`-only). Tooling inspection data is returned on `GET /api/state` under `scan.projects[i].tooling`.

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `ProjectTooling.project` | `GET /api/state` → `scan.projects[i].name` | `string` | None | `matches` |
| `ProjectTooling.rtk` | `GET /api/state` → `scan.projects[i].tooling.rtk` | `bool` | `true` → `Installed`, `false` → `Missing` (`Outdated` is never sent) | `needs-conversion` |
| `ProjectTooling.codex_hook` | `GET /api/state` → `scan.projects[i].tooling.codexHook` | `bool` | `true` → `Installed`, `false` → `Missing` | `needs-conversion` |
| `ProjectTooling.exploration_policy` | `GET /api/state` → `scan.projects[i].tooling.agentsPolicy` & `claudePolicy` | `bool` | `agentsPolicy \|\| claudePolicy` (or `&&`) → `Installed`, else `Missing` | `needs-conversion` |
| `ProjectTooling.jcodemunch` | `GET /api/state` → `scan.projects[i].tooling` (`agentsPolicy` / `claudePolicy`; no distinct binary/MCP check per project) | `bool` | Either reuse `agentsPolicy \|\| claudePolicy` or treat as `server-lacks` | `server-lacks` |
| `AgentTooling.agent` | `GET /api/state` → `scan.projects[0].tooling.tokeneconomizer.agents` (keys) | `object<string, bool>` | User-level map (`claude`, `codex`, `pi`, `opencode`, `hermes`) → `Vec<AgentTooling>` | `needs-conversion` |
| `AgentTooling.registered` | `GET /api/state` → `scan.projects[0].tooling.tokeneconomizer.agents[agent]` | `bool` | Map entry value | `needs-conversion` |

### 1.5 Settings (`OrchestratorProfile` & `OrchestratorRule` in `app/src/model.rs`, `app/src/views/settings.rs`)

> Note: `GET /api/strategy` returns `404` (`POST`-only).

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `OrchestratorProfile.id` | `GET /api/roles/orchestrator-profiles` → `profiles` (object keys) | `object<string, object>` | Object entries → `Vec<OrchestratorProfile>` | `needs-conversion` |
| `OrchestratorProfile.runtime` | `GET /api/roles/orchestrator-profiles` → `profiles[id].agent` | `string` | Field is named `agent` on the wire | `needs-conversion` |
| `OrchestratorProfile.model` | `GET /api/roles/orchestrator-profiles` → `profiles[id].model` | `string` | None | `matches` |
| `OrchestratorProfile.is_default` | `GET /api/roles/orchestrator-profiles` → `default` | `string` | `id == response.default` | `needs-conversion` |
| `OrchestratorProfile.role_check` | — | — | Not sent by server; leave `""` (renders `"—"`) | `server-lacks` |
| `OrchestratorProfile.projects` | `GET /api/state` → `scan.projects` (count where effective `orchestrator == id`) | `object[]` | Cross-route count against `scan.projects` + `strategy.projects` | `needs-conversion` |
| `OrchestratorRule.when` | — (agent2mind has no per-task-type/difficulty orchestrator routing rules) | — | Leave `orchestrator_rules` empty | `server-lacks` |
| `OrchestratorRule.profile` | — | — | Leave `orchestrator_rules` empty | `server-lacks` |

### 1.6 Dashboard (`Summary`, `Dispatch`, `Notice`, `server_label` in `app/src/state.rs` & `app/src/model.rs`, `app/src/views/dashboard.rs`)

| App field | Server route and JSON path | Type on the wire | Conversion needed | Status |
|---|---|---|---|---|
| `server_label` | `AppState::connect` (`config.base_url` host[:port]) or `GET /api/version` → `label` | `string` | Already computed in `AppState::connect`; `/api/version` `label` also available | `matches` |
| `Summary.running` | `GET /api/live/state?source=dispatch` (or SSE) → `snapshot.counts.fleet.running` | `int` | Parse from `snapshot.counts` (`Option<Value>`) | `needs-conversion` |
| `Summary.queued` | `GET /api/live/state?source=dispatch` → `snapshot.counts.fleet.queued` | `int` | Parse from `snapshot.counts` (`Option<Value>`) | `needs-conversion` |
| `Summary.merged_today` | — (`counts.fleet.completed`/`accepted` are snapshot totals, not today; `gate.byDay` is gate runs) | — | Not sent by server (`0` or `Option` change) | `server-lacks` |
| `Summary.held` | `GET /api/live/state?source=dispatch` → `snapshot.counts.fleet.awaitingOrchestrator + awaitingHuman` (or `coordination.counts.awaitingDecision`) | `int` | Sum `awaitingOrchestrator` + `awaitingHuman` (or `awaitingDecision`) | `needs-conversion` |
| `Summary.reassigned` | — | — | Not sent by server | `server-lacks` |
| `Dispatch.at` | `GET /api/live/state` → `snapshot.tasks[i].updatedAt` / `startedAt` / `assignedAt` (or `/api/coordination` → `handoffs[i].lastAt`) | `string \| null` | Pick first non-null timestamp | `needs-conversion` |
| `Dispatch.agent` | `GET /api/live/state` → `snapshot.tasks[i].agent` (or `handoffs[i].agent`) | `string \| null` | `null` → `""` | `needs-conversion` |
| `Dispatch.lane` | — (neither `snapshot.tasks` nor `handoffs` nor `/api/runs` includes `lane`) | — | Join from `FleetRow` by `agent`, or `""` (renders `"—"`) | `server-lacks` |
| `Dispatch.work` | `GET /api/live/state` → `snapshot.tasks[i].label` (or `handoffs[i].objective`) | `string` | None | `needs-conversion` |
| `Dispatch.result` | `GET /api/live/state` → `snapshot.tasks[i].lifecycle` (or `handoffs[i].status`) | `string` | Map `Lifecycle` (`Running`, `Completed`→`Merged`, `AwaitingReview`→`Review`, `AwaitingOrchestrator`/`AwaitingHuman`/`Blocked`→`Held`, `Failed`→`Failed`, `Queued`/`VerifyingAssignment`/`Dispatching`→`Queued`) | `needs-conversion` |
| `Notice.id` | `GET /api/notices` → `notices[i].id` (already wired in `state.rs`) | `string` | None | `matches` |
| `Notice.severity` | `GET /api/notices` → `notices[i].severity` (already wired in `state.rs`) | `string \| null` | `"high"`→`Danger`, `"medium"`→`Warning`, else `Info` | `needs-conversion` |
| `Notice.title` | `GET /api/notices` → `notices[i].title` (already wired in `state.rs`) | `string \| null` | Fallback to `kind` or `id` | `matches` |
| `Notice.body` | — (`state.rs` synthesizes from `kind · project · agent`) | — | Synthesized client-side; no `body` field on wire | `server-lacks` |
| `Notice.action` | — | — | Not sent by server; `state.rs` sets `None` | `server-lacks` |

---

## 2. Routes not read yet & `a2m-api` type coverage gaps

### Routes the app does not read yet (in `AppState::connect`)
1. `GET /api/state` (`Route::State` exists): needed for **Fleet**, **Projects**, **Tooling**, **Settings** (`projects` count), and **Providers** (embedded `providers` object). Note: server caches `/api/state` for 15 s; cold calls can take several seconds.
2. `GET /api/providers` (not in `a2m-api::Route`): needed for **Providers** if polled independently of `/api/state` (identical payload to `/api/state` → `providers`).
3. `GET /api/projects/audit` (not in `a2m-api::Route`): needed for **Projects** (`stale_lanes`). Cached 5 min on server; cold call can take >15 s.
4. `GET /api/roles/orchestrator-profiles` (not in `a2m-api::Route`): needed for **Settings** (`OrchestratorProfile` list and `default`) and **Projects** (`default` fallback for `orchestrator`).
5. `GET /api/roles` (not in `a2m-api::Route`): needed if **Providers** `bound_agents` / `models[].used_by` must reflect global role bindings (`"Role"`).

### Routes whose shape `crates/a2m-api` does not cover
- `Route::State` (`/api/state`): typed as `Untyped` (`serde_json::Value`). Needs structs (with `#[serde(flatten)] pub extra: Extra`) for `scan.agents`, `scan.projects` (including `docs`, `tooling`, `fleet`, `fleetAgents`), `strategy.agents`, `strategy.projects`, `providers`, and `summary.drift`.
- `Route::ProjectFleet` (`/api/projects/:name/fleet`): typed as `Untyped`.
- `Route::Coordination` (`/api/coordination`): typed as `Untyped` (`state.rs` currently indexes `Value` directly).
- `a2m_api::Snapshot::counts` and `a2m_api::Snapshot::agents` (`crates/a2m-api/src/live.rs`): both are `Option<Value>` / `Vec<Value>` instead of typed structs (`counts.fleet.{running, queued, awaitingOrchestrator, awaitingHuman, ...}`, `agents[].{id, model, lane, activeTaskIds, execution, readiness}`).
- Missing `Route` variants & response structs in `crates/a2m-api/src/routes.rs`: `/api/providers`, `/api/projects/audit`, `/api/roles/orchestrator-profiles`, `/api/roles`.

---

## 3. Open questions for the orchestrator & unverified items

### Open questions for L4
1. **`FleetRow.command`**: Leave as `None` (renders `"Not configured"`), or synthesize from `scan.agents[i].bin` + `observedFlags`?
2. **Non-`Option` fields the server lacks**: `Summary.merged_today`, `Summary.reassigned`, `OrchestratorProfile.role_check`, and `Notice.body` are non-`Option` in `model.rs` (contrast A1: fields the server does not send are `Option` and render as an em dash). Confirm whether L4 should render `0` / `""` (`"—"` in Settings) or if `model.rs` should be updated to `Option` in a separate orchestrator change.
3. **`ProjectRow.docs` (`[DocPresence; 4]`)**: `src/docs.mjs` tracks `{ readme, claude, agents, context, log, ladder, fleet, decisions, envExample, policy }` — it has no `index` or `glossary`. Confirm mapping `Schema` → `docs.fleet` (or `docs.context`), `Log` → `docs.log`, and `Index` / `Glossary` → `Missing`.
4. **`ProjectTooling.jcodemunch`**: `/api/state` exposes `agentsPolicy` and `claudePolicy` (used by `exploration_policy`), not per-project `jcodemunch-mcp` binary status. Should `jcodemunch` share `agentsPolicy || claudePolicy` or report `Missing` / `server-lacks`?
5. **`DashboardView` `Summary.held` & `recent_dispatches`**: Confirm mapping `held` = `counts.fleet.awaitingOrchestrator + awaitingHuman`, and `recent_dispatches` from `snapshot.tasks` (with `lane` joined from `FleetRow` or left `""` → `"—"`).
6. **Polling `/api/state` vs `/api/providers`**: Since `/api/state` already embeds `providers`, should L4 read `providers` from `/api/state` to avoid duplicate requests?

### What could not be verified
- `GET /api/tooling` and `GET /api/strategy` both returned `404` because they are `POST`-only in `src/server.mjs`.
- Live SSE `/api/live/stream` patch/heartbeat frames over time were not streamed (only `GET /api/live/state?source=dispatch` and `src/live-state.mjs` were inspected).
- `GET /api/projects/audit` timed out at 15 s on the first cold request and succeeded (`200`) on a 30 s timeout once warm; `{ error }` per-project failure entries were only verified in `src/projects-audit.mjs`, not observed on live healthy projects.
- `providers[i].models` string-element variant (`server.mjs:801-804`) was not present on the live server (which returned `{ id: "string" }` objects).
