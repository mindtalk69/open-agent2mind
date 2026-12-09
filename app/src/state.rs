//! Domain data shared by the views, with mutually exclusive sample and network feeds.

// The contract is introduced before its consumers (S0 and T4–T6).
#![allow(dead_code)]

use a2m_api::{
    AssessmentSummary, AssessmentsResponse, LiveMessage, LiveSource, NoticesResponse, PlanSummary,
    PlansResponse, Route, SnapshotMessage, Task,
};
use a2m_client::{Client, Config, Error, LiveEvent, ResyncHandle, StreamStatus};
use a2m_model::{
    Applied, AssessmentRow, LiveStore, PlanRow, assessment_rows, live_rows, plan_rows,
};
use futures_core::stream::Stream;
use gpui_kit::{Context, EventEmitter, Task as GpuiTask, http_client::Url};
use serde::{Deserialize, de::DeserializeOwned};
use std::{future::poll_fn, pin::pin, thread, time::Duration};
use tokio::sync::mpsc;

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
pub struct AppState {
    status: ConnectionStatus,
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
    feed: Option<GpuiTask<()>>,
}

enum FeedUpdate {
    Status(ConnectionStatus),
    Message(Box<LiveMessage>, ResyncHandle),
    Plans(Vec<PlanRow>, Vec<PlanSummary>),
    Assessments(Vec<AssessmentRow>),
    Coordination(Vec<CoordinationEntry>),
    Notices(Vec<Notice>),
}

// Each route has its own clock and request future, so a slow or failed route cannot
// hold up another route or the live feed. All futures belong to the existing network
// task and are dropped together when its GPUI receiver closes.
async fn document_feed<T: DeserializeOwned>(
    client: &Client,
    route: Route,
    updates: &mpsc::Sender<FeedUpdate>,
    map: impl Fn(T) -> Option<FeedUpdate>,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(15));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Ok(response) = client.get(&route).await
            && let Some(update) = map(response)
            && updates.send(update).await.is_err()
        {
            return;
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

async fn network_feed(config: Config, updates: &mpsc::Sender<FeedUpdate>) {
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
                document_feed(&client, Route::Plans, updates, |response: PlansResponse| {
                    response.ok.then(|| FeedUpdate::Plans(plan_rows(&response), response.plans))
                }),
                document_feed(&client, Route::Assessments, updates, |response: AssessmentsResponse| {
                    response.ok.then(|| FeedUpdate::Assessments(assessment_rows(&response)))
                }),
                document_feed(&client, Route::Coordination, updates, coordination_update),
                document_feed(&client, Route::Notices, updates, notices_update),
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
            || !self.plans.is_empty()
            || !self.plan_details.is_empty()
            || !self.assessments.is_empty()
            || !self.coordination.is_empty()
            || !self.notices.is_empty();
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
                        _ = network_feed(config, &updates) => {},
                    }
                });
            });
        if worker.is_err() {
            self.status = ConnectionStatus::Offline;
            Self::changed(cx);
            return;
        }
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
                                state.summary.merged_today = None;
                                state.summary.reassigned = None;
                                let before = state.live.snapshot().cloned();
                                if state.live.apply(&message) == Applied::ResyncNeeded {
                                    resync.resync();
                                }
                                before.as_ref() != state.live.snapshot()
                            }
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

    pub fn last_sync_at(&self) -> Option<&str> {
        self.live.snapshot()?.last_sync_at.as_deref()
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

    pub fn log(&self, _run_id: &str) -> &[String] {
        &self.sample_log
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
}
