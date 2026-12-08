# App state and view contract (Phase 1)

Foundation for tasks S0, S1 and T4–T7b. Written by the orchestrator; **workers must not change it**. If a
worker needs a different shape it reports back instead of editing. Design rules: [ui-design.md](ui-design.md).

## AppState (`app/src/state.rs`, owner: S1)

A GPUI entity, the single owner of domain data. Views never touch the network.

```rust
pub enum ConnectionStatus { Connecting, Live, Reconnecting { attempt: u32 }, Polling, Offline, AuthFailed, Stale }

pub struct FleetRow { pub agent: String, pub model: String, pub lane: String,
                      pub ready: bool, pub busy: bool, pub provider: String }   // moved from sample.rs

pub struct AppState { /* private fields */ }

impl AppState {
    pub fn sample(cx: &mut Context<Self>) -> Self;            // offline: fixtures from app/samples + a2m-model
    pub fn status(&self) -> ConnectionStatus;
    pub fn last_sync_at(&self) -> Option<&str>;                // ISO string as sent
    pub fn runs(&self) -> Vec<&a2m_api::Task>;                 // a2m_model::live_rows
    pub fn run(&self, id: &str) -> Option<&a2m_api::Task>;
    pub fn fleet(&self) -> &[FleetRow];
    pub fn plans(&self) -> &[a2m_model::PlanRow];  pub fn plan(&self, id: &str) -> Option<&a2m_api::PlanSummary>;
    pub fn assessments(&self) -> &[a2m_model::AssessmentRow];
    pub fn coordination(&self) -> &[CoordinationEntry];        // id, at, summary: String
    pub fn log(&self, run_id: &str) -> &[String];              // lines received so far (append-only)
    pub fn seq(&self) -> u64;
}
pub enum StateEvent { Changed }                                // cx.emit after every coherent update
impl EventEmitter<StateEvent> for AppState {}
```

Rules: `cx.notify()` once per coherent update; keep last good data when status is `Offline`/`Stale`; `AuthFailed`
is its own state. Network work runs from a named `start(cx)` method on a background task, never from `render`; results
carry `seq` and stale ones are dropped. Token comes from config/env provisionally (PRD R9); never logged or rendered.

## View contract

Every view is `Entity<XView>` with `XView::new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self`.
It subscribes to `StateEvent::Changed` in `new` and calls `cx.notify()`. Selection is a domain id (`Option<SharedString>`),
never a row index. Each view renders its own empty, offline and error text from ui-design §4. Navigation items:
Runs, Fleet, Plans, Assessments, Coordination (ids `nav-runs`, `nav-fleet`, `nav-plans`, `nav-assessments`,
`nav-coordination`; view ids `view-runs`, … `view-coordination`).

Module map: `views/live.rs` (Runs, T4), `fleet.rs` (T5), `plans.rs` (T6a), `assessments.rs` (T6b),
`coordination.rs` (T6c), `mod.rs` (Shell, S0), `state.rs` (S1). One task owns one file.

## Amendment A1 (2026-12-07, plan `oa2m-design`, task D3): design screens

Written by the orchestrator; workers must not change it. Owner of the code: D3 (`app/src/state.rs`, new `app/src/model.rs`,
`app/samples/*.json`). The views D4-D8 only read these selectors. All types are plain data (`Clone, Debug, PartialEq`), built
from agent2mind route responses (PRD R25); until the client is wired they come from `app/samples/`. Fields the server does not send are
`Option` and render as an em dash, never invented.

```rust
// app/src/model.rs
pub enum KeyState { Accepted, Rejected, Unknown }
pub struct ModelUse { pub model: String, pub used_by: Option<String> }          // e.g. Some("goose · default")
pub struct ProviderRow { pub id: String, pub label: String, pub key_state: KeyState, pub model_count: usize,
    pub endpoint: Option<String>, pub masked_key: Option<String>, pub key_source: Option<String>,
    pub fingerprint: Option<String>, pub last_checked: Option<String>,
    pub bound_agents: Vec<(String, String)>,   // (agent, "Default" | "Role" | "Fallback")
    pub models: Vec<ModelUse> }
pub enum DocPresence { Present, Missing }
pub struct ProjectRow { pub name: String, pub orchestrator: String, pub workers: Vec<String>,
    pub docs: [DocPresence; 4],                // schema, index, log, glossary
    pub stale_lanes: u32, pub has_lanes: bool, pub in_apply: bool }
pub enum ToolState { Installed, Missing, Outdated }
pub struct ProjectTooling { pub project: String, pub rtk: ToolState, pub codex_hook: ToolState,
    pub exploration_policy: ToolState, pub jcodemunch: ToolState }
pub struct AgentTooling { pub agent: String, pub registered: bool }             // TokenEconomizer
pub struct OrchestratorProfile { pub id: String, pub runtime: String, pub model: String, pub is_default: bool,
    pub role_check: String, pub projects: u32 }
pub enum RuleWhen { Project(String), TaskType(Vec<String>), TaskTypeAndDifficulty(Vec<String>, String), Anything }
pub struct OrchestratorRule { pub when: RuleWhen, pub profile: String }          // ordered; first match wins
pub struct Notice { pub id: String, pub severity: NoticeSeverity, pub title: String, pub body: String,
    pub action: Option<NoticeAction> }                                           // action label + target destination
pub enum NoticeSeverity { Info, Warning, Danger }
pub struct Dispatch { pub at: String, pub agent: String, pub lane: String, pub work: String, pub result: DispatchResult }
pub enum DispatchResult { Running, Merged, Review, Held, Failed, Queued }
pub struct Summary { pub running: u32, pub queued: u32, pub merged_today: u32, pub held: u32, pub reassigned: u32 }
```

New `AppState` selectors (same rules as above): `providers() -> &[ProviderRow]`, `projects() -> &[ProjectRow]`,
`project_tooling() -> &[ProjectTooling]`, `agent_tooling() -> &[AgentTooling]`, `orchestrator_profiles() -> &[OrchestratorProfile]`,
`orchestrator_rules() -> &[OrchestratorRule]`, `notices() -> &[Notice]`, `recent_dispatches() -> &[Dispatch]`,
`summary() -> Summary`, `server_label() -> &str`. `FleetRow` gains `status: AgentStatus { Ready, ModelDrift, NeedsSetup }`,
`merged_7d: Option<(u32, u32)>`, `flags: Option<String>`, `command: Option<String>`, `provider_order: Vec<String>`;
existing fields and callers stay valid. `rule_matches(project, task_type, difficulty) -> Option<usize>` is a pure function in
`model.rs` (Settings "Try it"). Samples use the numbers in the design (17 agents, 11 providers, 17 projects).
View ids: `view-dashboard`, `view-fleet`, `view-providers`, `view-projects`, `view-tooling`, `view-settings`.

## Amendment A2 (2026-12-08, plan `oa2m-live`, task L1)

`AppState::disconnected(server_label, cx)` builds an empty Offline state; `AppState::connect(config, cx)` starts the read-only network feed. `sample` is used only with `--sample`.
