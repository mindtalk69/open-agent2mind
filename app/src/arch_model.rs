//! Architecture command-center view-model: a port of agent2mind `public/arch-model.js` (plan
//! `oa2m-arch` revision 2, slice S1). Interface written by the orchestrator; workers implement the
//! bodies and must not change these signatures or types.
//!
//! Pure and GPUI-free, like the JS original: it turns data the client already holds (the raw
//! `/api/state` document, the live task list, the live snapshot's `coordination`) into what a panel
//! may display. It never invents progress, task names or timers.
//!
//! Port rules:
//! - Same branches, same precedence, same strings and limits as the JS function of the same name
//!   (`derive_agent` = `deriveAgent`, ...). Each fn names its JS source lines.
//! - The native client is read-only, so the JS `planState` (browser-local generate/apply/deploy
//!   state) is always absent: every branch that needs it takes its "no planState" path. A recorded
//!   plan still comes from `coordination.plan` (`deriveStage(null, coordination.plan)`).
//! - Project activity (`ARCH_UI.activity`) is not fetched: `latest` falls back to health history.
//! - Missing or malformed JSON fields read as the JS `undefined` would (absent / 0 / empty).

// The model is introduced before its view consumer (S2). `unused_variables` covers the todo!()
// bodies only; S1 removes it.
#![allow(dead_code, unused_variables)]

use a2m_api::{Lifecycle, Task};
use serde_json::Value;

/// `STATE_TONES` / `archTone`: the web palette names. S2 maps them to theme tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Idle,
    Cyan,
    Violet,
    Mint,
    Amber,
    Coral,
}

/// Agent card state (`STATE_LABELS` keys).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardState {
    #[default]
    Idle,
    Queued,
    Running,
    Waiting,
    Completed,
    Failed,
}

impl CardState {
    /// `STATE_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
        }
    }

    /// `STATE_TONES`.
    pub fn tone(self) -> Tone {
        match self {
            Self::Idle => Tone::Idle,
            Self::Queued => Tone::Violet,
            Self::Running => Tone::Cyan,
            Self::Waiting => Tone::Amber,
            Self::Completed => Tone::Mint,
            Self::Failed => Tone::Coral,
        }
    }
}

/// `STAGE_STEPS`: (key, label).
pub const STAGE_STEPS: [(&str, &str); 4] = [
    ("observe", "Observe"),
    ("plan", "Orchestrate"),
    ("execute", "Execute"),
    ("gate", "Gate"),
];

/// `EXCEPTION_TTL`: 8 hours.
pub const EXCEPTION_TTL_MS: i64 = 8 * 60 * 60 * 1000;

/// `short(value, n)`: collapse whitespace, trim, cut to `n` chars with a trailing `…`.
pub fn short(value: &str, n: usize) -> String {
    todo!("arch-model.js:37-40")
}

/// `resultTone` (arch-model.js:46-53).
pub fn result_tone(result: &str) -> Tone {
    todo!()
}

/// `deriveStage` return value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    /// One of the `STAGE_STEPS` keys, or `blocked`.
    pub key: &'static str,
    pub label: String,
    pub tone: Tone,
    /// Index into `STAGE_STEPS` (0..=3).
    pub step: u8,
    pub active: bool,
    pub error: bool,
}

/// `deriveStage(null, recordedPlan)` (arch-model.js:55-119), `planState` always absent.
/// `recorded_plan` is `coordination.plan` (used only when its `observed` is true; reads `state`,
/// `stateLabel`, `tone`, `ageMs`). Tone strings map through [`tone_from_str`].
pub fn derive_stage(recorded_plan: Option<&Value>) -> Stage {
    todo!()
}

/// Web tone string (`idle|cyan|violet|mint|amber|coral`) to [`Tone`]; anything else is `Idle`
/// (`archTone`, app.js).
pub fn tone_from_str(tone: &str) -> Tone {
    todo!()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    /// `project` or `history`; only `history` is reachable natively (no project activity).
    pub source: &'static str,
    pub date: Option<String>,
    pub text: String,
    pub result: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metric {
    pub label: &'static str,
    pub value: String,
    pub tone: Option<Tone>,
    /// Empty when the JS sets none.
    pub hint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressKind {
    Complete,
    Indeterminate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub kind: ProgressKind,
    pub label: String,
}

/// `deriveAgent` return value, minus the raw/input echo fields the view never reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCard {
    pub id: String,
    pub lane: String,
    pub model: Option<String>,
    pub provider: String,
    pub enabled: bool,
    pub ready: bool,
    pub dispatchable: bool,
    pub state: CardState,
    pub reason: String,
    pub task: String,
    pub progress: Option<Progress>,
    pub pending: bool,
    pub capacity_guess: bool,
    pub planned: bool,
    pub task_ids: Vec<String>,
    pub latest: Option<Latest>,
    /// At most 4 (`metricsFor`).
    pub metrics: Vec<Metric>,
    pub lane_seen: bool,
}

/// Inputs of one `deriveAgent` call, already looked up by id (app.js `archCards`).
/// Each `Value` is the matching object from `/api/state`, `None` when absent.
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentInput<'a> {
    /// `scan.agents[]` entry.
    pub agent: Option<&'a Value>,
    /// `strategy.agents[]` entry.
    pub strategy_agent: Option<&'a Value>,
    /// `capabilities.agents[]` entry (carries `capacity`, `health`, `tasks`).
    pub capability: Option<&'a Value>,
    /// `health.agents[id]`.
    pub health: Option<&'a Value>,
    /// `{id, lane, model, seen}` lane row (see [`derive_cards`]).
    pub lane: Option<&'a Value>,
    /// Project name when the map is scoped to one project.
    pub project: Option<&'a str>,
    /// `providerOf(agent, model)`; when `None` the JS fallback `agent.provider || id` applies.
    pub provider: Option<&'a str>,
    /// Lane exists in the project map but the agent is not in the scan.
    pub missing: bool,
}

/// `deriveAgent` (arch-model.js:187-294) with `planState`, `planEntry`, `deploy`, `activity` absent.
pub fn derive_agent(input: AgentInput<'_>) -> AgentCard {
    todo!()
}

/// app.js `archCards` (app.js:398-449) without a plan: fleet view (`project` None) builds one card
/// per `scan.agents`; a project view builds one per lane of that project. Project lanes come from
/// `strategy.projects[<name>]` lanes as app.js `archLaneRows` reads them (worker: read
/// app.js `archLaneRows` and port it inside this fn, keeping order). `state` is `/api/state`.
pub fn derive_cards(state: &Value, project: Option<&str>) -> Vec<AgentCard> {
    todo!()
}

/// `deriveAvailability` (arch-model.js:296-304).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Availability {
    pub total: u32,
    pub idle: u32,
    pub queued: u32,
    pub running: u32,
    pub waiting: u32,
    pub completed: u32,
    pub failed: u32,
    pub ready: u32,
}

pub fn derive_availability(cards: &[AgentCard]) -> Availability {
    todo!()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskAgent {
    pub id: String,
    pub ready: bool,
    pub dispatchable: bool,
    pub enabled: bool,
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRow {
    pub id: String,
    pub agents: Vec<TaskAgent>,
    pub available: u32,
    pub busy: u32,
}

/// `deriveTaskIndex` (arch-model.js:308-332); `capabilities` is `/api/state` `capabilities`.
pub fn derive_task_index(capabilities: Option<&Value>) -> Vec<TaskRow> {
    todo!()
}

/// One blocker or handoff line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub tone: Tone,
    pub text: String,
    pub detail: String,
    pub agent: Option<String>,
}

/// `deriveBlockers` (arch-model.js:334-366), no planState. `project_checked` is
/// `strategy.projects[name].apply === true` (app.js `archProjectChecked`); `lane_count` is the
/// project's lane count; `drift` is `summary.drift`. At most 4.
pub fn derive_blockers(
    cards: &[AgentCard],
    project: Option<&str>,
    project_checked: bool,
    lane_count: usize,
    drift: &[String],
) -> Vec<Note> {
    todo!()
}

/// `deriveHandoffs` (arch-model.js:368-406), no planState and no project activity: only the
/// fleet-view health branch can produce rows. `health` is `/api/state` `health`. At most 3.
pub fn derive_handoffs(health: Option<&Value>, project: Option<&str>) -> Vec<Note> {
    todo!()
}

/// `deriveObjective` (arch-model.js:408-424), no planState. `summary` is `/api/state` `summary`.
pub fn derive_objective(
    project: Option<&str>,
    project_checked: bool,
    lane_count: usize,
    summary: Option<&Value>,
) -> String {
    todo!()
}

/// `summarizeRun` (arch-model.js:426-437).
pub fn summarize_run(summary: Option<&Value>, gate: Option<&Value>) -> String {
    todo!()
}

/// Execution counts for one scope: live-store.js `bucket` over tasks (live-store.js:705-743).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecScope {
    pub total: u32,
    pub active: u32,
    pub running: u32,
    pub waiting: u32,
    pub verifying: u32,
    pub failed: u32,
    pub completed: u32,
    pub cancelled: u32,
    pub unknown: u32,
    pub awaiting_review: u32,
    pub awaiting_orchestrator: u32,
    pub awaiting_human: u32,
}

/// live-store.js `freshness` states as the native client knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    Live,
    Stale,
    Reconnecting,
    Disconnected,
}

/// `orchestratorSummary` subset the model reads (`scope`, `fleet`, `freshness`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Execution {
    pub scope: ExecScope,
    pub fleet: ExecScope,
    pub freshness: Freshness,
    /// `freshness.lastSyncAt != null`.
    pub synced: bool,
}

/// live-store.js `countsFor` + `bucket` (live-store.js:698-754): fleet = all tasks, scope = tasks of
/// `project` (all tasks when `None`). Lifecycle buckets exactly as `bucket` counts them.
pub fn exec_counts(tasks: &[&Task], project: Option<&str>) -> (ExecScope, ExecScope) {
    todo!()
}

/// Same lifecycle-to-bucket rule `exec_counts` uses, exposed for tests and the motion layer.
pub fn is_active_lifecycle(lifecycle: Lifecycle) -> bool {
    todo!()
}

/// Hermes / JEV / reviewer card (`deriveHermes` / `deriveJev` / `deriveReviewer`), fields the view
/// reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleCard {
    pub role: &'static str,
    pub role_detail: &'static str,
    /// Raw state word (`idle`, `running`, `unknown`, `checking`, or the coordination record's).
    pub state: String,
    pub state_label: String,
    pub tone: Tone,
    pub active: bool,
    pub detail: String,
    pub observed: bool,
}

/// One row of Hermes' execution order (`deriveHermes` `order`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderRow {
    pub id: String,
    pub lane: String,
    pub state: CardState,
    pub planned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hermes {
    pub card: RoleCard,
    /// Always map order natively (no planState); label `Map order`.
    pub order: Vec<OrderRow>,
    /// At most 3 (`returns`).
    pub returns: Vec<Note>,
    /// At most 6 (`managedTasks`).
    pub tasks: Vec<TaskRow>,
    pub assigned_count: u32,
    pub running_count: u32,
}

/// `hasActiveWorkFor` (arch-model.js:452-459).
pub fn has_active_work(
    execution: Option<&Execution>,
    availability: &Availability,
    cards: &[AgentCard],
) -> bool {
    todo!()
}

/// `deriveHermes` (arch-model.js:461-599), no planState. `coordination` is the scoped
/// coordination object from [`coordination_for`].
pub fn derive_hermes(
    cards: &[AgentCard],
    stage: &Stage,
    task_index: &[TaskRow],
    coordination: Option<&Value>,
    execution: Option<&Execution>,
    availability: &Availability,
) -> Hermes {
    todo!()
}

/// `deriveJev` (arch-model.js:601-642).
pub fn derive_jev(
    coordination: Option<&Value>,
    execution: Option<&Execution>,
    availability: &Availability,
    cards: &[AgentCard],
) -> RoleCard {
    todo!()
}

/// `deriveReviewer` (arch-model.js:647-685).
pub fn derive_reviewer(execution: Option<&Execution>) -> RoleCard {
    todo!()
}

/// live-store.js `coordinationFor` (live-store.js:410-436) over the live snapshot's `coordination`.
pub fn coordination_for(coordination: Option<&Value>, project: Option<&str>) -> Option<Value> {
    todo!()
}

/// `deriveCoordination` `collaboration` + `summary` (arch-model.js:687-721).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collaboration {
    pub live: bool,
    pub label: String,
    pub detail: String,
    /// `Hermes … · JEV … · …` line.
    pub summary: String,
}

pub fn derive_collaboration(
    coordination: Option<&Value>,
    hermes: &Hermes,
    jev: &RoleCard,
) -> Collaboration {
    todo!()
}

/// `deriveException` (arch-model.js:728-749); `assignments` is `/api/state` `assignments`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exception {
    pub active: bool,
    pub label: String,
    pub reason: Option<String>,
    pub task_id: Option<String>,
    pub at: Option<String>,
    pub closed: bool,
    pub stale: bool,
}

pub fn derive_exception(assignments: Option<&Value>, now_ms: i64) -> Exception {
    todo!()
}

/// `deriveOverall` (arch-model.js:799-862), no planState; plus app.js `archOverall`'s
/// `Unmapped` case for a project with no cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overall {
    pub label: String,
    pub tone: Tone,
    pub detail: String,
}

pub fn derive_overall(
    stage: &Stage,
    availability: &Availability,
    summary: Option<&Value>,
    execution: Option<&Execution>,
    coordination: Option<&Value>,
) -> Overall {
    todo!()
}

/// Everything the Architecture view draws, built once per state change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchView {
    pub title: String,
    pub subtitle: String,
    pub stage: Stage,
    pub objective: String,
    pub summary_text: String,
    pub cards: Vec<AgentCard>,
    pub availability: Availability,
    pub execution: Option<Execution>,
    /// At most 4 (`deriveOrchestrator` `tasks`).
    pub tasks: Vec<TaskRow>,
    pub hermes: Hermes,
    pub jev: RoleCard,
    pub reviewer: RoleCard,
    pub collaboration: Collaboration,
    pub blockers: Vec<Note>,
    pub handoffs: Vec<Note>,
    pub exception: Exception,
    pub overall: Overall,
    /// `stage.active || hasActiveWork`.
    pub active: bool,
}

/// What the client holds, borrowed from `AppState`.
#[derive(Clone, Copy, Debug)]
pub struct ArchInput<'a> {
    /// Raw `/api/state` document; `None` before the first one (the view shows its loading state).
    pub state: Option<&'a Value>,
    /// Live tasks (`AppState::runs`).
    pub tasks: &'a [&'a Task],
    /// Live snapshot `coordination`.
    pub coordination: Option<&'a Value>,
    /// `None` = fleet view.
    pub project: Option<&'a str>,
    /// `None` when there is no live store yet (JS `execLiveExecutionSummary` returns null).
    pub freshness: Option<(Freshness, bool)>,
    pub now_ms: i64,
}

/// app.js `buildArchModel` + `deriveOrchestrator` + `archOverall`, natively: no planState,
/// controller label and `can.*` buttons omitted (read-only client).
pub fn derive(input: ArchInput<'_>) -> ArchView {
    todo!()
}

/// One segment of a rounded orthogonal route (`routePath`, arch-model.js:868-900).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RouteSeg {
    Move(f32, f32),
    Line(f32, f32),
    /// Quadratic corner: control point, end point.
    Quad((f32, f32), (f32, f32)),
}

/// `routePath` as segments, same corner rule (radius clamped to half of each leg, collinear
/// points become a plain line, non-finite points dropped).
pub fn route_path(points: &[(f32, f32)], radius: f32) -> Vec<RouteSeg> {
    todo!()
}

/// SVG `d` string of [`route_path`], formatted exactly like the JS (`fmt`: one decimal, `0` for
/// |n| < 0.005), so the JS test expectations port verbatim.
pub fn route_path_svg(points: &[(f32, f32)], radius: f32) -> String {
    todo!()
}

/// Map arrangement constants (arch-model.js:904-906).
pub const MAP_CARD: f32 = 304.0;
pub const MAP_GAP: f32 = 24.0;
pub const MAP_PAD: f32 = 40.0;

/// `mapWorldWidth`.
pub fn map_world_width(cols: u32) -> f32 {
    todo!()
}

/// `edgeScale` (arch-model.js:957).
pub fn edge_scale(scale: f32) -> f32 {
    todo!()
}
