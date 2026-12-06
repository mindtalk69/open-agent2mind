//! Domain data shared by the Phase 1 views. The initial feed is entirely offline.

// The contract is introduced before its consumers (S0 and T4–T6).
#![allow(dead_code)]

use a2m_api::{
    AssessmentSummary, AssessmentsResponse, LiveMessage, PlanSummary, SnapshotMessage, Task,
};
use a2m_model::{AssessmentRow, LiveStore, PlanRow, assessment_rows, live_rows, plan_rows};
use gpui_kit::{Context, EventEmitter};
use serde::Deserialize;

use crate::sample;

// Integration tests include state.rs directly without main.rs's module declarations.
#[cfg(test)]
#[path = "model.rs"]
mod model;
#[cfg(test)]
pub use self::model::*;
#[cfg(not(test))]
pub use crate::model::*;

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateEvent {
    Changed,
}

impl EventEmitter<StateEvent> for AppState {}

impl AppState {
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
