//! Domain data shared by the views, with mutually exclusive sample and network feeds.

// The contract is introduced before its consumers (S0 and T4–T6).
#![allow(dead_code)]

use a2m_api::{
    AssessmentSummary, AssessmentsResponse, Lifecycle, LiveMessage, LiveSource, NoticesResponse,
    PlanSummary, PlansResponse, Route, Snapshot, SnapshotMessage, Task,
};
use a2m_client::{Client, Config, Error, LiveEvent, ResyncHandle, StreamStatus};
use a2m_model::{
    Applied, AssessmentRow, LiveStore, PlanRow, assessment_rows, live_rows, plan_rows,
};
use futures_core::stream::Stream;
use gpui_kit::{Context, EventEmitter, Task as GpuiTask, http_client::Url};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{future::poll_fn, pin::pin, thread, time::Duration};
use tokio::sync::{mpsc, watch};

use crate::sample;

// Keep one model module for both the application and tests that include state.rs directly.
#[path = "model.rs"]
mod model;
pub use self::model::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connecting,
    Live,
    Reconnecting {
        attempt: u32,
    },
    Polling,
    #[default]
    Offline,
    AuthFailed,
    Stale,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FleetRow {
    pub agent: String,
    pub model: String,
    pub lane: String,
    pub ready: bool,
    pub busy: bool,
    pub provider: String,
    #[serde(default)]
    pub status: AgentStatus,
    #[serde(default)]
    pub merged_7d: Option<(u32, u32)>,
    #[serde(default)]
    pub flags: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub provider_order: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct CoordinationEntry {
    pub id: String,
    pub at: String,
    pub summary: String,
}

#[derive(Default)]
struct LiveDocuments {
    state: Value,
    audit: Value,
    profiles: Value,
    roles: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunLogTarget {
    pub run_id: String,
    pub project: String,
    pub worktree: String,
    // Distinguish queued replies even when selection goes A -> B -> A.
    pub generation: u64,
}

#[derive(Default)]
pub(crate) struct RunLogState {
    target: Option<RunLogTarget>,
    pub lines: Vec<String>,
    pub partial: String,
    pub offset: u64,
}

struct RunLogChunk<'a> {
    offset: u64,
    size: u64,
    text: &'a str,
    reset: bool,
}

fn run_log_chunk(response: &Value) -> Option<RunLogChunk<'_>> {
    if response["ok"].as_bool() != Some(true) {
        return None;
    }
    Some(RunLogChunk {
        offset: response["offset"].as_u64()?,
        size: response["size"].as_u64()?,
        text: response["text"].as_str()?,
        reset: response["reset"].as_bool()?,
    })
}

impl RunLogState {
    pub(crate) fn new(target: Option<RunLogTarget>) -> Self {
        Self {
            target,
            ..Self::default()
        }
    }

    /// Pure reducer: offsets are bytes supplied by the server, never text lengths.
    pub(crate) fn apply(&mut self, target: &RunLogTarget, from: u64, response: &Value) -> bool {
        if self.target.as_ref() != Some(target) || self.offset != from {
            return false;
        }
        let Some(chunk) = run_log_chunk(response) else {
            return false;
        };
        let before = self.lines.clone();
        if chunk.reset {
            self.lines.clear();
            self.partial.clear();
        }
        self.partial.push_str(chunk.text);
        // Normalize after joining, including a CRLF divided across requests.
        let text = self.partial.replace("\r\n", "\n");
        let mut parts = text.split('\n');
        self.partial = parts.next_back().unwrap_or_default().to_owned();
        self.lines.extend(parts.map(str::to_owned));
        let excess = self.lines.len().saturating_sub(5000);
        self.lines.drain(..excess);
        self.offset = chunk.offset;
        self.lines != before
    }
}

#[derive(Default)]
pub struct AppState {
    status: ConnectionStatus,
    /// False until the first successful `/api/state` document is applied.
    state_loaded: bool,
    live: LiveStore,
    fleet: Vec<FleetRow>,
    providers: Vec<ProviderRow>,
    projects: Vec<ProjectRow>,
    project_tooling: Vec<ProjectTooling>,
    agent_tooling: Vec<AgentTooling>,
    orchestrator_profiles: Vec<OrchestratorProfile>,
    orchestrator_rules: Vec<OrchestratorRule>,
    notices: Vec<Notice>,
    recent_dispatches: Vec<Dispatch>,
    summary: Summary,
    server_label: String,
    plans: Vec<PlanRow>,
    plan_details: Vec<PlanSummary>,
    assessments: Vec<AssessmentRow>,
    coordination: Vec<CoordinationEntry>,
    sample_log: Vec<String>,
    selected_run: Option<String>,
    run_log: RunLogState,
    run_log_generation: u64,
    run_log_target: Option<watch::Sender<Option<RunLogTarget>>>,
    documents: LiveDocuments,
    feed: Option<GpuiTask<()>>,
}

pub(crate) enum FeedUpdate {
    Status(ConnectionStatus),
    Message(Box<LiveMessage>, ResyncHandle),
    Plans(Vec<PlanRow>, Vec<PlanSummary>),
    Assessments(Vec<AssessmentRow>),
    Coordination(Vec<CoordinationEntry>),
    Notices(Vec<Notice>),
    Fleet(Vec<FleetRow>),
    Document(Route, Value),
    RunLog {
        target: RunLogTarget,
        from: u64,
        response: Value,
    },
}

/// `/api/state` is untyped; preserve every scanned agent even if some fields are absent.
pub(crate) fn fleet_update(response: &Value) -> Option<FeedUpdate> {
    if response.get("ok").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    let agents = response.get("scan")?.get("agents")?.as_array()?;
    let strategy = response["strategy"]["agents"].as_array();
    let bindings = response["providers"]["bindings"].as_array();
    let drift = response["summary"]["drift"].as_array();
    Some(FeedUpdate::Fleet(
        agents
            .iter()
            .map(|entry| {
                let id = entry["id"].as_str().unwrap_or_default();
                let binding = bindings.and_then(|bindings| {
                    bindings
                        .iter()
                        .find(|binding| binding["agent"].as_str() == Some(id))
                });
                let ready = entry["ready"].as_bool().unwrap_or_default();
                FleetRow {
                    agent: id.into(),
                    model: entry["model"]["value"].as_str().unwrap_or_default().into(),
                    lane: entry["lane"]
                        .as_str()
                        .or_else(|| {
                            strategy?
                                .iter()
                                .find(|agent| agent["id"].as_str() == Some(id))?["lane"]
                                .as_str()
                        })
                        .unwrap_or_default()
                        .into(),
                    ready,
                    busy: false,
                    provider: binding
                        .and_then(|binding| binding["provider"].as_str())
                        .or_else(|| entry["aiProvider"].as_str())
                        .unwrap_or_default()
                        .into(),
                    status: if drift
                        .is_some_and(|ids| ids.iter().any(|value| value.as_str() == Some(id)))
                    {
                        AgentStatus::ModelDrift
                    } else if !ready {
                        AgentStatus::NeedsSetup
                    } else {
                        AgentStatus::Ready
                    },
                    merged_7d: None,
                    flags: ["observedFlags", "baseFlags"]
                        .into_iter()
                        .filter_map(|key| entry[key].as_str())
                        .find(|flags| !flags.is_empty())
                        .map(str::to_owned),
                    command: None,
                    provider_order: binding.map_or_else(Vec::new, |binding| {
                        binding["provider"]
                            .as_str()
                            .into_iter()
                            .chain(
                                binding["fallback"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(Value::as_str),
                            )
                            .map(str::to_owned)
                            .collect()
                    }),
                }
            })
            .collect(),
    ))
}

/// Fan out one state response; failed scans leave every screen's last good rows intact.
pub(crate) fn state_updates(response: &Value) -> Vec<FeedUpdate> {
    if response["ok"].as_bool() == Some(false) || !response["scan"].is_object() {
        return Vec::new();
    }
    let mut updates: Vec<_> = fleet_update(response).into_iter().collect();
    updates.push(FeedUpdate::Document(Route::State, response.clone()));
    updates
}

pub(crate) fn provider_rows(response: &Value) -> Vec<ProviderRow> {
    provider_rows_with_roles(response, &Value::Null)
}

pub(crate) fn provider_rows_with_roles(response: &Value, roles: &Value) -> Vec<ProviderRow> {
    let bindings = response["providers"]["bindings"].as_array();
    response["providers"]["providers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|provider| {
            let id = provider["id"].as_str().unwrap_or_default();
            let models = provider["models"].as_array();
            ProviderRow {
                id: id.into(),
                label: [provider["label"].as_str(), provider["kindLabel"].as_str()]
                    .into_iter()
                    .flatten()
                    .find(|label| !label.is_empty())
                    .unwrap_or(id)
                    .into(),
                key_state: if provider["validation"]["ok"].as_bool() == Some(false) {
                    KeyState::Rejected
                } else if provider["validationStatus"].as_str() == Some("accepted") {
                    KeyState::Accepted
                } else {
                    KeyState::Unknown
                },
                model_count: models.map_or(0, Vec::len),
                endpoint: provider["endpoint"]
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned),
                masked_key: provider["credential"]["masked"].as_str().map(str::to_owned),
                key_source: provider["credential"]["source"].as_str().map(str::to_owned),
                fingerprint: provider["credential"]["fingerprint"]
                    .as_str()
                    .map(str::to_owned),
                last_checked: provider["validation"]["validatedAt"]
                    .as_str()
                    .map(str::to_owned),
                bound_agents: bindings
                    .into_iter()
                    .flatten()
                    .flat_map(|binding| {
                        let agent = binding["agent"].as_str().unwrap_or_default();
                        let default = binding["provider"].as_str() == Some(id);
                        let fallback = binding["fallback"].as_array().is_some_and(|fallbacks| {
                            fallbacks.iter().any(|value| value.as_str() == Some(id))
                        });
                        [(default, "Default"), (fallback, "Fallback")]
                            .into_iter()
                            .filter(|(bound, _)| *bound)
                            .map(move |(_, kind)| (agent.to_owned(), kind.to_owned()))
                    })
                    .chain(
                        roles["roles"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .filter(|(_, binding)| binding["provider"].as_str() == Some(id))
                            .map(|(role, _)| (role.clone(), "Role".into())),
                    )
                    .collect(),
                models: models
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| {
                        let model = entry.as_str().or_else(|| entry["id"].as_str())?;
                        let used_by = bindings.into_iter().flatten().find_map(|binding| {
                            // The server keys providerModels by provider ID, with the model as its value.
                            (binding["providerModels"][id].as_str() == Some(model))
                                .then(|| binding["agent"].as_str())
                                .flatten()
                                .map(|agent| format!("{agent} · default"))
                        });
                        Some(ModelUse {
                            model: model.into(),
                            used_by,
                        })
                    })
                    .collect(),
            }
        })
        .collect()
}

fn doc_presence(value: &Value) -> DocPresence {
    match value.as_bool() {
        Some(true) => DocPresence::Present,
        Some(false) => DocPresence::Missing,
        None => DocPresence::Unknown,
    }
}

pub(crate) fn project_rows(response: &Value) -> Vec<ProjectRow> {
    live_project_rows(response, &Value::Null, &Value::Null)
}

pub(crate) fn live_project_rows(
    response: &Value,
    audit: &Value,
    profiles: &Value,
) -> Vec<ProjectRow> {
    response["scan"]["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|project| {
            let name = project["name"].as_str().unwrap_or_default();
            let strategy = &response["strategy"]["projects"][name];
            ProjectRow {
                name: name.into(),
                workers: project["fleetAgents"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                orchestrator: project["fleet"]["policy"]["orchestrator"]
                    .as_str()
                    .or_else(|| strategy["policy"]["orchestrator"].as_str())
                    .or_else(|| profiles["default"].as_str())
                    .unwrap_or_default()
                    .into(),
                docs: [
                    doc_presence(&project["docs"]["fleet"]),
                    DocPresence::Unknown,
                    doc_presence(&project["docs"]["log"]),
                    DocPresence::Unknown,
                ],
                has_lanes: project["hasFleet"].as_bool() == Some(true)
                    && project.get("fleet").is_none_or(|fleet| {
                        fleet["lanes"]
                            .as_array()
                            .is_some_and(|lanes| !lanes.is_empty())
                    }),
                in_apply: strategy["apply"].as_bool() == Some(true),
                stale_lanes: audit["projects"][name]
                    .get("summary")
                    .filter(|_| audit["projects"][name].get("error").is_none())
                    .and_then(|summary| summary["stale"].as_u64())
                    .and_then(|count| u32::try_from(count).ok())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

pub(crate) fn orchestrator_profile_rows(
    response: &Value,
    projects: &[ProjectRow],
) -> Vec<OrchestratorProfile> {
    let mut rows: Vec<_> = response["profiles"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, profile)| profile.is_object())
        .map(|(id, profile)| OrchestratorProfile {
            id: id.clone(),
            runtime: profile["agent"].as_str().unwrap_or_default().into(),
            model: profile["model"].as_str().unwrap_or_default().into(),
            is_default: response["default"].as_str() == Some(id),
            role_check: String::new(),
            projects: projects
                .iter()
                .filter(|project| project.orchestrator == *id)
                .count() as u32,
        })
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

fn tool_state(value: Option<bool>) -> ToolState {
    match value {
        Some(true) => ToolState::Installed,
        Some(false) => ToolState::Missing,
        None => ToolState::Unknown,
    }
}

pub(crate) fn project_tooling_rows(response: &Value) -> Vec<ProjectTooling> {
    response["scan"]["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|project| {
            let tooling = &project["tooling"];
            let exploration_policy = match (
                tooling["agentsPolicy"].as_bool(),
                tooling["claudePolicy"].as_bool(),
            ) {
                (Some(true), _) | (_, Some(true)) => ToolState::Installed,
                (Some(false), _) | (_, Some(false)) => ToolState::Missing,
                (None, None) => ToolState::Unknown,
            };
            ProjectTooling {
                project: project["name"].as_str().unwrap_or_default().into(),
                rtk: tool_state(tooling["rtk"].as_bool()),
                codex_hook: tool_state(tooling["codexHook"].as_bool()),
                exploration_policy,
                jcodemunch: ToolState::Unknown,
            }
        })
        .collect()
}

pub(crate) fn agent_tooling_rows(response: &Value) -> Vec<AgentTooling> {
    let agents = response["scan"]["projects"]
        .as_array()
        .and_then(|projects| projects.first())
        .and_then(|project| project["tooling"]["tokeneconomizer"]["agents"].as_object());
    let mut rows: Vec<_> = agents
        .into_iter()
        .flatten()
        .filter_map(|(agent, registered)| {
            Some(AgentTooling {
                agent: agent.clone(),
                registered: registered.as_bool()?,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.agent.cmp(&b.agent));
    rows
}

pub(crate) fn fleet_busy(agent: &str, snapshot: &Snapshot) -> bool {
    snapshot.tasks.iter().any(|task| {
        task.agent.as_deref() == Some(agent)
            && !task.lifecycle.is_terminal()
            && !task.lifecycle.is_review()
    })
}

pub(crate) fn summary_from_snapshot(snapshot: &Snapshot) -> Summary {
    let count = |key: &str| {
        snapshot
            .counts
            .as_ref()
            .and_then(|counts| counts["fleet"][key].as_u64())
            .and_then(|count| u32::try_from(count).ok())
            .unwrap_or_default()
    };
    Summary {
        running: count("running"),
        queued: count("queued"),
        held: count("awaitingOrchestrator").saturating_add(count("awaitingHuman")),
        merged_today: None,
        reassigned: None,
    }
}

pub(crate) fn recent_dispatches(snapshot: &Snapshot, fleet: &[FleetRow]) -> Vec<Dispatch> {
    let mut rows: Vec<_> = snapshot
        .tasks
        .iter()
        .filter_map(|task| {
            let result = match task.lifecycle {
                Lifecycle::Running => DispatchResult::Running,
                Lifecycle::Completed => DispatchResult::Merged,
                Lifecycle::AwaitingReview => DispatchResult::Review,
                Lifecycle::AwaitingOrchestrator | Lifecycle::AwaitingHuman | Lifecycle::Blocked => {
                    DispatchResult::Held
                }
                Lifecycle::Failed => DispatchResult::Failed,
                Lifecycle::Queued | Lifecycle::VerifyingAssignment | Lifecycle::Dispatching => {
                    DispatchResult::Queued
                }
                _ => return None,
            };
            let agent = task.agent.as_deref().unwrap_or_default();
            Some(Dispatch {
                at: task
                    .updated_at
                    .as_ref()
                    .or(task.started_at.as_ref())
                    .or(task.assigned_at.as_ref())
                    .cloned()
                    .unwrap_or_default(),
                agent: agent.into(),
                lane: fleet
                    .iter()
                    .find(|row| row.agent == agent)
                    .map(|row| row.lane.clone())
                    .unwrap_or_default(),
                work: task.label.clone(),
                result,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.at.cmp(&a.at));
    rows.truncate(20);
    rows
}

// Each route has its own clock and request future, so a slow or failed route cannot
// hold up another route or the live feed. All futures belong to the existing network
// task and are dropped together when its GPUI receiver closes.
async fn document_feed<T: DeserializeOwned, U: IntoIterator<Item = FeedUpdate>>(
    client: &Client,
    route: Route,
    updates: &mpsc::Sender<FeedUpdate>,
    map: impl Fn(T) -> U,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(15));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Ok(response) = client.get(&route).await {
            for update in map(response) {
                if updates.send(update).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn coordination_update(response: serde_json::Value) -> Option<FeedUpdate> {
    if response.get("ok").and_then(|value| value.as_bool()) == Some(false) {
        return None;
    }
    let entries = response.get("recent")?.as_array()?;
    Some(FeedUpdate::Coordination(
        entries
            .iter()
            .filter_map(|entry| {
                Some(CoordinationEntry {
                    id: entry.get("id")?.as_str()?.into(),
                    at: entry.get("at")?.as_str()?.into(),
                    summary: entry
                        .get("detail")
                        .and_then(|value| value.as_str())
                        .filter(|detail| !detail.is_empty())
                        .or_else(|| entry.get("type").and_then(|value| value.as_str()))
                        .unwrap_or_default()
                        .into(),
                })
            })
            .collect(),
    ))
}

fn notices_update(response: NoticesResponse) -> Option<FeedUpdate> {
    if !response.ok {
        return None;
    }
    Some(FeedUpdate::Notices(
        response
            .notices
            .into_iter()
            .filter(|notice| !notice.dismissed)
            .map(|notice| Notice {
                severity: match notice.severity.as_deref() {
                    Some("high") => NoticeSeverity::Danger,
                    Some("medium") => NoticeSeverity::Warning,
                    _ => NoticeSeverity::Info,
                },
                body: [
                    notice.kind.as_deref(),
                    notice.project.as_deref(),
                    notice.agent.as_deref(),
                ]
                .into_iter()
                .flatten()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
                title: notice
                    .title
                    .or(notice.kind)
                    .unwrap_or_else(|| notice.id.clone()),
                id: notice.id,
                action: None,
            })
            .collect(),
    ))
}

async fn run_log_feed(
    client: &Client,
    mut targets: watch::Receiver<Option<RunLogTarget>>,
    updates: &mpsc::Sender<FeedUpdate>,
) {
    'selection: loop {
        let target = targets.borrow_and_update().clone();
        let Some(target) = target else {
            if targets.changed().await.is_err() {
                return;
            }
            continue;
        };
        let mut offset = 0;
        loop {
            let route = Route::RunsLog {
                project: target.project.clone(),
                worktree: target.worktree.clone(),
                offset,
            };
            let response = tokio::select! {
                biased;
                changed = targets.changed() => {
                    if changed.is_err() { return; }
                    continue 'selection;
                }
                response = client.get::<Value>(&route) => response,
            };
            let mut catch_up = false;
            if let Ok(response) = response
                && let Some(chunk) = run_log_chunk(&response)
            {
                let from = offset;
                offset = chunk.offset;
                catch_up = offset < chunk.size;
                if updates
                    .send(FeedUpdate::RunLog {
                        target: target.clone(),
                        from,
                        response,
                    })
                    .await
                    .is_err()
                {
                    return;
                }
            }
            if !catch_up {
                // Sleep after each response: slow requests never create a burst of missed ticks.
                tokio::select! {
                    changed = targets.changed() => {
                        if changed.is_err() { return; }
                        continue 'selection;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(1500)) => {},
                }
            }
        }
    }
}

async fn network_feed(
    config: Config,
    targets: watch::Receiver<Option<RunLogTarget>>,
    updates: &mpsc::Sender<FeedUpdate>,
) {
    let Ok(client) = Client::new(config) else {
        let _ = updates
            .send(FeedUpdate::Status(ConnectionStatus::Offline))
            .await;
        return;
    };
    loop {
        match client.get::<serde_json::Value>(&Route::Version).await {
            Ok(_) => break,
            Err(Error::HttpStatus { code: 401 | 403 }) => {
                let _ = updates
                    .send(FeedUpdate::Status(ConnectionStatus::AuthFailed))
                    .await;
                return;
            }
            Err(_) => {
                let _ = updates
                    .send(FeedUpdate::Status(ConnectionStatus::Offline))
                    .await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
    tokio::select! {
        _ = live_feed(&client, updates) => {},
        _ = async {
            tokio::join!(
                run_log_feed(&client, targets, updates),
                document_feed(&client, Route::Plans, updates, |response: PlansResponse| {
                    response.ok.then(|| FeedUpdate::Plans(plan_rows(&response), response.plans))
                }),
                document_feed(&client, Route::Assessments, updates, |response: AssessmentsResponse| {
                    response.ok.then(|| FeedUpdate::Assessments(assessment_rows(&response)))
                }),
                document_feed(&client, Route::Coordination, updates, coordination_update),
                document_feed(&client, Route::Notices, updates, notices_update),
                document_feed(&client, Route::State, updates, |response: Value| state_updates(&response)),
                document_feed(&client, Route::ProjectsAudit, updates, |response: Value| {
                    [FeedUpdate::Document(Route::ProjectsAudit, response)]
                }),
                document_feed(&client, Route::OrchestratorProfiles, updates, |response: Value| {
                    [FeedUpdate::Document(Route::OrchestratorProfiles, response)]
                }),
                document_feed(&client, Route::Roles, updates, |response: Value| {
                    [FeedUpdate::Document(Route::Roles, response)]
                }),
            );
        } => {},
    }
}

async fn live_feed(client: &Client, updates: &mpsc::Sender<FeedUpdate>) {
    let (stream, resync) = client.live(LiveSource::Dispatch, None);
    let mut stream = pin!(stream);
    while let Some(event) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        let update = match event {
            LiveEvent::Status(status) => FeedUpdate::Status(match status {
                StreamStatus::Connecting => ConnectionStatus::Connecting,
                StreamStatus::Live => ConnectionStatus::Live,
                StreamStatus::Reconnecting { attempt } => {
                    ConnectionStatus::Reconnecting { attempt }
                }
                StreamStatus::Polling => ConnectionStatus::Polling,
            }),
            LiveEvent::Message(message) => FeedUpdate::Message(Box::new(message), resync.clone()),
        };
        if updates.send(update).await.is_err() {
            return;
        }
    }
    let _ = updates
        .send(FeedUpdate::Status(ConnectionStatus::Offline))
        .await;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateEvent {
    Changed,
}

impl EventEmitter<StateEvent> for AppState {}

impl AppState {
    /// Offline, no data. `server_label` is host[:port] only.
    pub fn disconnected(server_label: String, _cx: &mut Context<Self>) -> Self {
        Self {
            server_label,
            ..Self::default()
        }
    }

    /// Stand-in for a feed status in integration view tests; connect() owns the
    /// real transitions and only the feed may publish status changes.
    #[cfg(test)]
    pub fn test_status(&mut self, status: ConnectionStatus) {
        self.status = status;
    }

    /// Read-only network feed. Replaces any earlier feed; dropping the entity stops it.
    pub fn connect(&mut self, config: Config, cx: &mut Context<Self>) {
        // Derive only the authority's host and port; credentials, path and query never
        // enter presentation state, including when the client rejects the configuration.
        let server_label = Url::parse(&config.base_url)
            .ok()
            .and_then(|url| {
                let host = url.host_str()?;
                Some(match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host.to_owned(),
                })
            })
            .unwrap_or_default();
        let changed = self.status != ConnectionStatus::Connecting
            || self.server_label != server_label
            || self.live.snapshot().is_some()
            || !self.fleet.is_empty()
            || !self.providers.is_empty()
            || !self.projects.is_empty()
            || !self.project_tooling.is_empty()
            || !self.agent_tooling.is_empty()
            || !self.orchestrator_profiles.is_empty()
            || !self.orchestrator_rules.is_empty()
            || !self.recent_dispatches.is_empty()
            || self.summary != Summary::default()
            || !self.plans.is_empty()
            || !self.plan_details.is_empty()
            || !self.assessments.is_empty()
            || !self.coordination.is_empty()
            || !self.notices.is_empty()
            || !self.run_log.lines.is_empty()
            || self.state_loaded;
        // Dropping the previous task discards its queued updates. Each explicit connect
        // starts a new feed, clearing all previous domain data (including sample data).
        *self = Self {
            status: ConnectionStatus::Connecting,
            server_label,
            ..Self::default()
        };
        if changed {
            Self::changed(cx);
        }

        let (updates, mut receiver) = mpsc::channel(32);
        let (target_sender, targets) = watch::channel(None);
        let worker = thread::Builder::new()
            .name("agent2mind-live".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    let _ = updates.blocking_send(FeedUpdate::Status(ConnectionStatus::Offline));
                    return;
                };
                runtime.block_on(async {
                    // Receiver ownership is the cancellation token, including during requests,
                    // retry sleeps, and an idle SSE body. Nothing retains the GPUI entity.
                    tokio::select! {
                        biased;
                        _ = updates.closed() => {},
                        _ = network_feed(config, targets, &updates) => {},
                    }
                });
            });
        if worker.is_err() {
            self.status = ConnectionStatus::Offline;
            Self::changed(cx);
            return;
        }
        self.run_log_target = Some(target_sender);
        self.feed = Some(cx.spawn(async move |this, cx| {
            while let Some(update) = receiver.recv().await {
                if this
                    .update(cx, |state, cx| {
                        let changed = match update {
                            FeedUpdate::Status(status) => {
                                let changed = state.status != status;
                                state.status = status;
                                changed
                            }
                            FeedUpdate::Message(message, resync) => {
                                let before = state.live.snapshot().cloned();
                                if state.live.apply(&message) == Applied::ResyncNeeded {
                                    resync.resync();
                                }
                                state.refresh_live_views();
                                before.as_ref() != state.live.snapshot()
                            }
                            FeedUpdate::Fleet(rows) => {
                                let before = std::mem::replace(&mut state.fleet, rows);
                                state.refresh_live_views();
                                before != state.fleet
                            }
                            FeedUpdate::Document(route, response) => {
                                state.apply_document(route, response)
                            }
                            FeedUpdate::RunLog {
                                target,
                                from,
                                response,
                            } => state.run_log.apply(&target, from, &response),
                            FeedUpdate::Plans(rows, details) => {
                                let changed = state.plans != rows || state.plan_details != details;
                                state.plans = rows;
                                state.plan_details = details;
                                changed
                            }
                            FeedUpdate::Assessments(rows) => {
                                let changed = state.assessments != rows;
                                state.assessments = rows;
                                changed
                            }
                            FeedUpdate::Coordination(entries) => {
                                let changed = state.coordination != entries;
                                state.coordination = entries;
                                changed
                            }
                            FeedUpdate::Notices(notices) => {
                                let changed = state.notices != notices;
                                state.notices = notices;
                                changed
                            }
                        };
                        if changed {
                            Self::changed(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Retain each route's last good input, then rebuild all cross-route joins together.
    pub(crate) fn apply_document(&mut self, route: Route, response: Value) -> bool {
        if response["ok"].as_bool() == Some(false) {
            return false;
        }
        let (input, key) = match route {
            Route::State => (&mut self.documents.state, "scan"),
            Route::ProjectsAudit => (&mut self.documents.audit, "projects"),
            Route::OrchestratorProfiles => (&mut self.documents.profiles, "profiles"),
            Route::Roles => (&mut self.documents.roles, "roles"),
            _ => return false,
        };
        if !response[key].is_object() || *input == response {
            return false;
        }
        *input = response;
        // The first applied state document ends the load wait; the notification
        // must fire exactly once, on that false→true change.
        let loaded = route == Route::State && !self.state_loaded;
        if loaded {
            self.state_loaded = true;
        }
        self.refresh_document_views() || loaded
    }

    fn refresh_document_views(&mut self) -> bool {
        let projects = live_project_rows(
            &self.documents.state,
            &self.documents.audit,
            &self.documents.profiles,
        );
        let providers = provider_rows_with_roles(&self.documents.state, &self.documents.roles);
        let profiles = orchestrator_profile_rows(&self.documents.profiles, &projects);
        let project_tooling = project_tooling_rows(&self.documents.state);
        let agent_tooling = agent_tooling_rows(&self.documents.state);
        let changed = self.projects != projects
            || self.providers != providers
            || self.orchestrator_profiles != profiles
            || self.project_tooling != project_tooling
            || self.agent_tooling != agent_tooling
            || !self.orchestrator_rules.is_empty();
        self.projects = projects;
        self.providers = providers;
        self.orchestrator_profiles = profiles;
        self.project_tooling = project_tooling;
        self.agent_tooling = agent_tooling;
        self.orchestrator_rules.clear();
        changed
    }

    fn refresh_live_views(&mut self) {
        if let Some(snapshot) = self.live.snapshot() {
            for row in &mut self.fleet {
                row.busy = fleet_busy(&row.agent, snapshot);
            }
            self.summary = summary_from_snapshot(snapshot);
            self.recent_dispatches = recent_dispatches(snapshot, &self.fleet);
        }
        self.refresh_run_log_target();
    }

    pub fn sample(cx: &mut Context<Self>) -> Self {
        let state = match Self::load_sample() {
            Ok(state) => state,
            Err(error) => {
                eprintln!("Could not load embedded app samples: {error}");
                Self::default()
            }
        };
        Self::changed(cx);
        state
    }

    fn load_sample() -> Result<Self, serde_json::Error> {
        let mut live = sample::live()?;
        // Expand the one-run wire fixture without bypassing the model's snapshot reducer.
        if let Some(mut snapshot) = live.snapshot().cloned() {
            if let Some(template) = snapshot.tasks.first().cloned() {
                for (agent, label) in [
                    ("codex", "Sample core implementation"),
                    ("agy", "Sample frontend implementation"),
                    ("codebuddy", "Sample independent review"),
                ] {
                    let mut run = template.clone();
                    run.id = format!("sample/{agent}@2026-12-06T10:00:00Z");
                    run.attempt_id = format!("{}#1", run.id);
                    run.agent = Some(agent.into());
                    run.worktree = Some(format!("sample-{agent}"));
                    run.label = label.into();
                    snapshot.tasks.push(run);
                }
            }
            live.apply(&LiveMessage::Snapshot(Box::new(SnapshotMessage {
                seq: snapshot.seq,
                revision: snapshot.revision,
                at: Some(snapshot.generated_at.clone()),
                reason: snapshot.reason.clone(),
                snapshot,
            })));
        }
        let plans = sample::plans()?;
        // Sample assessments refer to the same plans that the detail selector exposes.
        let assessments = AssessmentsResponse {
            ok: true,
            enabled: true,
            assessments: plans
                .plans
                .iter()
                .take(2)
                .map(|plan| AssessmentSummary {
                    id: format!("assessment-{}", plan.id),
                    task_id: None,
                    project: plan.project.clone(),
                    revision: Some(plan.revision.into()),
                    state: plan.state.clone(),
                    requires: Vec::new(),
                    summary: plan.objective.clone(),
                    updated_at: None,
                    stages: vec!["local".into(), "verification".into()],
                    extra: Default::default(),
                })
                .collect(),
            extra: Default::default(),
        };
        let tooling = sample::tooling()?;
        let orchestrators = sample::orchestrators()?;
        let dispatches = sample::dispatches()?;
        Ok(Self {
            status: ConnectionStatus::Offline,
            state_loaded: false,
            live,
            fleet: sample::fleet()?,
            providers: sample::providers()?,
            projects: sample::projects()?,
            project_tooling: tooling.projects,
            agent_tooling: tooling.agents,
            orchestrator_profiles: orchestrators.profiles,
            orchestrator_rules: orchestrators.rules,
            notices: sample::notices()?,
            recent_dispatches: dispatches.dispatches,
            summary: dispatches.summary,
            server_label: dispatches.server_label,
            plans: plan_rows(&plans),
            plan_details: plans.plans,
            assessments: assessment_rows(&assessments),
            coordination: serde_json::from_str(include_str!("../samples/coordination.json"))?,
            sample_log: (1..=500)
                .map(|n| format!("[00:00:01] worker: line {n}"))
                .collect(),
            feed: None,
            documents: LiveDocuments::default(),
            selected_run: None,
            run_log: RunLogState::default(),
            run_log_generation: 0,
            run_log_target: None,
        })
    }

    /// Start the state feed from a lifecycle hook or event, never from `render`.
    ///
    /// This offline seam has no configuration and starts no background work. A later
    /// task will wire the client here, retain its task handle on this entity, and
    /// apply results through the GPUI context with sequence checks before notifying.
    /// For now, preserve all last good data and report Offline; repeated starts are
    /// inert when the status is already Offline.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        if self.status != ConnectionStatus::Offline {
            self.status = ConnectionStatus::Offline;
            Self::changed(cx);
        }
    }

    fn changed(cx: &mut Context<Self>) {
        cx.notify();
        cx.emit(StateEvent::Changed);
    }

    pub fn status(&self) -> ConnectionStatus {
        self.status
    }

    /// True while the first `/api/state` response has not arrived and the feed can
    /// still succeed, so views show progress instead of "nothing there" empty states.
    pub fn is_loading(&self) -> bool {
        !self.state_loaded
            && !matches!(
                self.status,
                ConnectionStatus::Offline | ConnectionStatus::AuthFailed
            )
    }

    pub fn last_sync_at(&self) -> Option<&str> {
        self.live.snapshot()?.last_sync_at.as_deref()
    }

    /// The raw `/api/state` document (`arch_model::ArchInput::state`); `None` until the first one.
    pub fn raw_state(&self) -> Option<&Value> {
        self.state_loaded.then_some(&self.documents.state)
    }

    /// The live snapshot's server-derived `coordination` (`arch_model::ArchInput::coordination`).
    pub fn live_coordination(&self) -> Option<&Value> {
        self.live
            .snapshot()
            .and_then(|snapshot| snapshot.coordination.as_ref())
    }

    /// True once a live snapshot exists (`arch_model::ArchInput::freshness` is `None` before).
    pub fn has_live_snapshot(&self) -> bool {
        self.live.snapshot().is_some()
    }

    pub fn runs(&self) -> Vec<&Task> {
        live_rows(&self.live)
    }

    pub fn run(&self, id: &str) -> Option<&Task> {
        self.live.task(id)
    }

    pub fn fleet(&self) -> &[FleetRow] {
        &self.fleet
    }

    pub fn providers(&self) -> &[ProviderRow] {
        &self.providers
    }

    pub fn projects(&self) -> &[ProjectRow] {
        &self.projects
    }

    pub fn project_tooling(&self) -> &[ProjectTooling] {
        &self.project_tooling
    }

    pub fn agent_tooling(&self) -> &[AgentTooling] {
        &self.agent_tooling
    }

    pub fn orchestrator_profiles(&self) -> &[OrchestratorProfile] {
        &self.orchestrator_profiles
    }

    pub fn orchestrator_rules(&self) -> &[OrchestratorRule] {
        &self.orchestrator_rules
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    pub fn recent_dispatches(&self) -> &[Dispatch] {
        &self.recent_dispatches
    }

    pub fn summary(&self) -> Summary {
        self.summary.clone()
    }

    pub fn server_label(&self) -> &str {
        &self.server_label
    }

    pub fn plans(&self) -> &[PlanRow] {
        &self.plans
    }

    pub fn plan(&self, id: &str) -> Option<&PlanSummary> {
        self.plan_details.iter().find(|plan| plan.id == id)
    }

    pub fn assessments(&self) -> &[AssessmentRow] {
        &self.assessments
    }

    pub fn coordination(&self) -> &[CoordinationEntry] {
        &self.coordination
    }

    pub fn select_run(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        if self.run_log_target.is_none() || self.selected_run.as_deref() == id {
            return;
        }
        self.selected_run = id.map(str::to_owned);
        if self.refresh_run_log_target() {
            Self::changed(cx);
        }
    }

    fn refresh_run_log_target(&mut self) -> bool {
        let Some(sender) = &self.run_log_target else {
            return false;
        };
        let mut target = self.selected_run.as_deref().and_then(|id| {
            let task = self.live.task(id)?;
            Some(RunLogTarget {
                run_id: id.into(),
                project: task.project.clone()?,
                worktree: task.worktree.clone()?,
                generation: self.run_log_generation,
            })
        });
        if target == self.run_log.target {
            return false;
        }
        self.run_log_generation += 1;
        if let Some(target) = &mut target {
            target.generation = self.run_log_generation;
        }
        let changed = !self.run_log.lines.is_empty();
        self.run_log = RunLogState::new(target.clone());
        let _ = sender.send(target);
        changed
    }

    pub fn log(&self, run_id: &str) -> &[String] {
        if self.feed.is_none() {
            &self.sample_log
        } else if self.selected_run.as_deref() == Some(run_id) {
            &self.run_log.lines
        } else {
            &[]
        }
    }

    pub fn seq(&self) -> u64 {
        self.live.seq()
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{AppContext, TestAppContext};

    use super::*;

    #[gpui_kit::test]
    fn start_notifies_once_and_preserves_last_good_data(cx: &mut TestAppContext) {
        let state = cx.new(AppState::sample);
        let before = state.read_with(cx, |state, _| {
            (
                state.live.snapshot().cloned(),
                state.fleet.clone(),
                state.plans.clone(),
                state.plan_details.clone(),
                state.assessments.clone(),
                state.coordination.clone(),
                state.sample_log.clone(),
            )
        });
        let changes = Rc::new(Cell::new(0));
        let notifications = Rc::new(Cell::new(0));
        let _subscription = cx.update(|cx| {
            let changes = changes.clone();
            cx.subscribe(&state, move |state, _: &StateEvent, cx| {
                assert_eq!(state.read(cx).status(), ConnectionStatus::Offline);
                changes.set(changes.get() + 1);
            })
        });
        let _observer = cx.update(|cx| {
            let notifications = notifications.clone();
            cx.observe(&state, move |_, _| {
                notifications.set(notifications.get() + 1);
            })
        });
        for (index, status) in [
            ConnectionStatus::Connecting,
            ConnectionStatus::Live,
            ConnectionStatus::Reconnecting { attempt: 3 },
            ConnectionStatus::Polling,
            ConnectionStatus::AuthFailed,
            ConnectionStatus::Stale,
        ]
        .into_iter()
        .enumerate()
        {
            // Stand in for the status a future client update will set.
            state.update(cx, |state, _| state.status = status);
            state.update(cx, AppState::start);
            cx.run_until_parked();
            assert_eq!(changes.get(), index + 1);
            assert_eq!(notifications.get(), index + 1);
            state.read_with(cx, |state, _| {
                assert_eq!(state.status(), ConnectionStatus::Offline);
                assert_eq!(
                    (
                        state.live.snapshot().cloned(),
                        state.fleet.clone(),
                        state.plans.clone(),
                        state.plan_details.clone(),
                        state.assessments.clone(),
                        state.coordination.clone(),
                        state.sample_log.clone(),
                    ),
                    before
                );
            });
            state.update(cx, AppState::start);
            cx.run_until_parked();
            assert_eq!(changes.get(), index + 1);
            assert_eq!(notifications.get(), index + 1);
        }
    }

    #[gpui_kit::test]
    fn is_loading_until_the_first_state_document(cx: &mut TestAppContext) {
        let state = cx.new(|cx| AppState::disconnected("mlk-server".into(), cx));
        state.read_with(cx, |state, _| {
            // Default and sample-constructed states are Offline, not loading.
            assert_eq!(state.status(), ConnectionStatus::Offline);
            assert!(!state.is_loading());
        });

        // While the feed can still deliver the first state, the wait is visible.
        for status in [ConnectionStatus::Connecting, ConnectionStatus::Live] {
            state.update(cx, |state, _| state.status = status);
            state.read_with(cx, |state, _| assert!(state.is_loading()));
        }

        // Offline and auth failures end the wait even though data is still absent.
        for status in [ConnectionStatus::AuthFailed, ConnectionStatus::Offline] {
            state.update(cx, |state, _| state.status = status);
            state.read_with(cx, |state, _| assert!(!state.is_loading()));
        }

        state.update(cx, |state, _| state.status = ConnectionStatus::Live);
        // A failed state response keeps the wait: the feed retries every 15 s.
        state.update(cx, |state, _| {
            assert!(!state.apply_document(Route::State, serde_json::json!({"ok": false})));
        });
        state.read_with(cx, |state, _| assert!(state.is_loading()));

        // The first applied state document ends the wait.
        state.update(cx, |state, _| {
            assert!(state.apply_document(
                Route::State,
                serde_json::json!({"ok": true, "scan": {"agents": []}})
            ));
        });
        state.read_with(cx, |state, _| assert!(!state.is_loading()));
        // Other documents never end the wait.
        state.update(cx, |state, _| state.state_loaded = false);
        state.update(cx, |state, _| {
            state.apply_document(
                Route::ProjectsAudit,
                serde_json::json!({"ok": true, "projects": {}}),
            );
        });
        state.read_with(cx, |state, _| assert!(state.is_loading()));
    }
}
