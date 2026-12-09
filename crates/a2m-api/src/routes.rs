//! Response types for the Phase-1 read routes (PRD R7). Every route is GET.
//! Fields are typed where the agent2mind source pins them. Everything else stays in `extra` or `Value`
//! until a task needs it; extending a type is an orchestrator change.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Extra;

/// Every Phase-1 route. The client builds its URLs from this list only, which keeps it read-only (R8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// `/api/state`: Fleet aggregate; server-side cache of 15 s.
    State,
    LiveStream {
        source: crate::LiveSource,
        run: Option<String>,
    },
    LiveState {
        source: crate::LiveSource,
        run: Option<String>,
        since: Option<u64>,
        boot: Option<String>,
    },
    Plans,
    Plan {
        id: String,
    },
    Assessments,
    Coordination,
    CoordinationInbox {
        limit: Option<u32>,
    },
    Notices,
    RunsLog {
        project: String,
        worktree: String,
        offset: u64,
    },
    OrcaOutput {
        dispatch: String,
        cursor: Option<String>,
    },
    ProjectFleet {
        name: String,
    },
    Version,
    /// `/api/projects/audit`: per-project lane audit (`projects[name].summary.stale`); cold calls can exceed 15 s.
    ProjectsAudit,
    /// `/api/roles/orchestrator-profiles` -> `{ok, profiles, default}`.
    OrchestratorProfiles,
    /// `/api/roles`: role bindings.
    Roles,
}

impl Route {
    /// Path plus query, unencoded values. The client percent-encodes values when it builds the URL.
    pub fn path_and_query(&self) -> (String, Vec<(&'static str, String)>) {
        use Route::*;
        let src = |s: &crate::LiveSource| match s {
            crate::LiveSource::Dispatch => "dispatch".to_string(),
            crate::LiveSource::Orca => "orca".to_string(),
        };
        match self {
            State => ("/api/state".into(), vec![]),
            LiveStream { source, run } => {
                let mut q = vec![("source", src(source))];
                if let Some(r) = run {
                    q.push(("run", r.clone()));
                }
                ("/api/live/stream".into(), q)
            }
            LiveState {
                source,
                run,
                since,
                boot,
            } => {
                let mut q = vec![("source", src(source))];
                if let Some(r) = run {
                    q.push(("run", r.clone()));
                }
                if let Some(s) = since {
                    q.push(("since", s.to_string()));
                }
                if let Some(b) = boot {
                    q.push(("boot", b.clone()));
                }
                ("/api/live/state".into(), q)
            }
            Plans => ("/api/plans".into(), vec![]),
            Plan { id } => (format!("/api/plans/{id}"), vec![]),
            Assessments => ("/api/assessments".into(), vec![]),
            Coordination => ("/api/coordination".into(), vec![]),
            CoordinationInbox { limit } => (
                "/api/coordination/inbox".into(),
                limit
                    .map(|l| vec![("limit", l.to_string())])
                    .unwrap_or_default(),
            ),
            Notices => ("/api/notices".into(), vec![]),
            RunsLog {
                project,
                worktree,
                offset,
            } => (
                "/api/runs/log".into(),
                vec![
                    ("project", project.clone()),
                    ("worktree", worktree.clone()),
                    ("offset", offset.to_string()),
                ],
            ),
            OrcaOutput { dispatch, cursor } => {
                let mut q = vec![("dispatch", dispatch.clone())];
                if let Some(c) = cursor {
                    q.push(("cursor", c.clone()));
                }
                ("/api/runs/orca-output".into(), q)
            }
            ProjectFleet { name } => (format!("/api/projects/{name}/fleet"), vec![]),
            Version => ("/api/version".into(), vec![]),
            ProjectsAudit => ("/api/projects/audit".into(), vec![]),
            OrchestratorProfiles => ("/api/roles/orchestrator-profiles".into(), vec![]),
            Roles => ("/api/roles".into(), vec![]),
        }
    }
}

/// `GET /api/plans` → `{ok, store, plans:[planSummary]}` (server.mjs:534-538).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlansResponse {
    pub ok: bool,
    #[serde(default)]
    pub plans: Vec<PlanSummary>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// `GET /api/plans/:id` → `{ok, plan}`; 404 when unknown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanResponse {
    pub ok: bool,
    pub plan: PlanSummary,
}

/// `planSummary` (agent2mind src/plan.mjs:1252-1292).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub id: String,
    pub revision: u64,
    pub state: String,
    pub state_label: String,
    pub tone: String,
    pub objective: Option<String>,
    pub project: Option<String>,
    #[serde(default)]
    pub blocking: Vec<Value>,
    #[serde(default)]
    pub advisory: Vec<Value>,
    #[serde(default)]
    pub tasks: Vec<PlanTask>,
    pub counts: Option<Value>,
    pub orchestrator_label: Option<String>,
    pub hermes_label: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanTask {
    pub id: String,
    pub state: String,
    pub agent: Option<String>,
    pub attempt: Option<u32>,
    #[serde(default)]
    pub depends_on: Vec<String>,
}

/// `GET /api/assessments` → `{ok, enabled, store, supervisor, assessments}` (server.mjs:530-533, top 50).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssessmentsResponse {
    pub ok: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub assessments: Vec<AssessmentSummary>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentSummary {
    pub id: String,
    pub task_id: Option<String>,
    pub project: Option<String>,
    pub revision: Option<Value>,
    pub state: String,
    #[serde(default)]
    pub requires: Vec<Value>,
    pub summary: Option<String>,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub stages: Vec<Value>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// `GET /api/notices` → `{ok, at, notices, unread}` (src/notices.mjs:149-171).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoticesResponse {
    pub ok: bool,
    pub at: Option<String>,
    #[serde(default)]
    pub notices: Vec<Notice>,
    #[serde(default)]
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub id: String,
    pub at: String,
    pub kind: Option<String>,
    pub severity: Option<String>,
    pub title: Option<String>,
    pub agent: Option<String>,
    pub project: Option<String>,
    #[serde(default)]
    pub dismissed: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// `GET /api/version` → `{ok, …build, label}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionResponse {
    pub ok: bool,
    pub label: Option<String>,
    #[serde(flatten)]
    pub build: Extra,
}

/// Routes whose shape Phase 1 does not pin yet: `/api/state`, `/api/coordination`,
/// `/api/coordination/inbox`, `/api/projects/:name/fleet`, `/api/runs/log`, `/api/runs/orca-output`.
/// T2 reads what it needs from the `Value`; typing more of them is an orchestrator change.
pub type Untyped = Value;
