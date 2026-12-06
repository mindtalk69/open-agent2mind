//! Frozen local data only. No client or network runtime is used by this prototype.

use a2m_api::{LiveMessage, PlansResponse};
use a2m_model::LiveStore;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct FleetRow {
    pub agent: String,
    pub model: String,
    pub lane: String,
    pub ready: bool,
    pub busy: bool,
    pub provider: String,
}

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
