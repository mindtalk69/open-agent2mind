//! Plain data for the design screens and ordered orchestrator selection.

// The design contract is introduced before all of its view consumers.
#![allow(dead_code)]

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum KeyState {
    Accepted,
    Rejected,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ModelUse {
    pub model: String,
    pub used_by: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ProviderRow {
    pub id: String,
    pub label: String,
    pub key_state: KeyState,
    pub model_count: usize,
    pub endpoint: Option<String>,
    pub masked_key: Option<String>,
    pub key_source: Option<String>,
    pub fingerprint: Option<String>,
    pub last_checked: Option<String>,
    pub bound_agents: Vec<(String, String)>,
    pub models: Vec<ModelUse>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum DocPresence {
    Present,
    Missing,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ProjectRow {
    pub name: String,
    pub orchestrator: String,
    pub workers: Vec<String>,
    pub docs: [DocPresence; 4],
    pub stale_lanes: u32,
    pub has_lanes: bool,
    pub in_apply: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum ToolState {
    Installed,
    Missing,
    Outdated,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ProjectTooling {
    pub project: String,
    pub rtk: ToolState,
    pub codex_hook: ToolState,
    pub exploration_policy: ToolState,
    pub jcodemunch: ToolState,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct AgentTooling {
    pub agent: String,
    pub registered: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct OrchestratorProfile {
    pub id: String,
    pub runtime: String,
    pub model: String,
    pub is_default: bool,
    pub role_check: String,
    pub projects: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum RuleWhen {
    Project(String),
    TaskType(Vec<String>),
    TaskTypeAndDifficulty(Vec<String>, String),
    Anything,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct OrchestratorRule {
    pub when: RuleWhen,
    pub profile: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub severity: NoticeSeverity,
    pub title: String,
    pub body: String,
    pub action: Option<NoticeAction>,
}

/// A1 describes an action as a label and target destination.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct NoticeAction {
    pub label: String,
    pub target: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum NoticeSeverity {
    Info,
    Warning,
    Danger,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Dispatch {
    pub at: String,
    pub agent: String,
    pub lane: String,
    pub work: String,
    pub result: DispatchResult,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum DispatchResult {
    Running,
    Merged,
    Review,
    Held,
    Failed,
    Queued,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Summary {
    pub running: u32,
    pub queued: u32,
    pub merged_today: Option<u32>,
    pub held: u32,
    pub reassigned: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum AgentStatus {
    #[default]
    Ready,
    ModelDrift,
    NeedsSetup,
}

pub fn rule_matches(
    rules: &[OrchestratorRule],
    project: &str,
    task_type: &str,
    difficulty: &str,
) -> Option<usize> {
    rules.iter().position(|rule| match &rule.when {
        RuleWhen::Project(name) => name == project,
        RuleWhen::TaskType(types) => types.iter().any(|kind| kind == task_type),
        RuleWhen::TaskTypeAndDifficulty(types, level) => {
            level == difficulty && types.iter().any(|kind| kind == task_type)
        }
        RuleWhen::Anything => true,
    })
}
