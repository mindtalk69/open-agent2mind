//! Frozen local data only. No client or network runtime is used by this prototype.

use a2m_api::{LiveMessage, PlansResponse};
use a2m_model::LiveStore;
use serde::Deserialize;

use crate::state::{
    AgentTooling, Dispatch, Notice, OrchestratorProfile, OrchestratorRule, ProjectRow,
    ProjectTooling, ProviderRow, Summary,
};

pub use crate::state::FleetRow;

pub fn live() -> Result<LiveStore, serde_json::Error> {
    let mut store = LiveStore::new();
    for text in [
        include_str!("../../crates/a2m-api/tests/fixtures/sse-initial-snapshot.json"),
        include_str!("../../crates/a2m-api/tests/fixtures/patch.json"),
    ] {
        let message: LiveMessage = serde_json::from_str(text)?;
        // Keep reducer ordering rules: the supplied seq-2 patch is older than the seq-4 snapshot.
        store.apply(&message);
    }
    Ok(store)
}

pub fn fleet() -> Result<Vec<FleetRow>, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/fleet.json"))
}

pub fn plans() -> Result<PlansResponse, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/plans.json"))
}

pub fn providers() -> Result<Vec<ProviderRow>, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/providers.json"))
}

pub fn projects() -> Result<Vec<ProjectRow>, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/projects.json"))
}

#[derive(Deserialize)]
pub struct ToolingSample {
    pub projects: Vec<ProjectTooling>,
    pub agents: Vec<AgentTooling>,
}

pub fn tooling() -> Result<ToolingSample, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/tooling.json"))
}

#[derive(Deserialize)]
pub struct OrchestratorsSample {
    pub profiles: Vec<OrchestratorProfile>,
    pub rules: Vec<OrchestratorRule>,
}

pub fn orchestrators() -> Result<OrchestratorsSample, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/orchestrators.json"))
}

pub fn notices() -> Result<Vec<Notice>, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/notices.json"))
}

#[derive(Deserialize)]
pub struct DispatchesSample {
    pub dispatches: Vec<Dispatch>,
    pub summary: Summary,
    pub server_label: String,
}

pub fn dispatches() -> Result<DispatchesSample, serde_json::Error> {
    serde_json::from_str(include_str!("../samples/dispatches.json"))
}
