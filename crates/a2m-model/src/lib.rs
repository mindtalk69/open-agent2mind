//! GPUI-free view models: live state reducer and view selectors (Phase-1 task T2).

use std::collections::HashSet;

use a2m_api::{
    AssessmentsResponse, Connection, LiveMessage, Notice, NoticesResponse, PlansResponse, Snapshot,
    Task,
};
use serde_json::Value;

/// The result of applying one live-feed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    Replaced,
    Patched,
    Ignored,
    ResyncNeeded,
}

/// The last accepted live state. Only a snapshot can initialize or replace a feed.
#[derive(Debug, Clone, Default)]
pub struct LiveStore {
    snapshot: Option<Snapshot>,
}

impl LiveStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, msg: &LiveMessage) -> Applied {
        if let LiveMessage::Snapshot(message) = msg {
            self.snapshot = Some(message.snapshot.clone());
            return Applied::Replaced;
        }
        let Some(state) = self.snapshot.as_mut() else {
            return Applied::ResyncNeeded;
        };
        match msg {
            LiveMessage::Patch(patch) => {
                if let Some(result) = check_order(state, &patch.boot_id, patch.seq) {
                    return result;
                }
                for task in &patch.tasks {
                    if let Some(existing) = state.tasks.iter_mut().find(|t| t.id == task.id) {
                        existing.clone_from(task);
                    } else {
                        state.tasks.push(task.clone());
                    }
                }
                state.tasks.retain(|task| !patch.removed.contains(&task.id));
                state.agents.clone_from(&patch.agents);
                state.review.clone_from(&patch.review);
                state.counts.clone_from(&patch.counts);
                if let Some(coordination) = &patch.coordination {
                    state.coordination.clone_from(coordination);
                }
                state.connection.clone_from(&patch.connection);
                state.last_sync_at.clone_from(&patch.last_sync_at);
                state.seq = patch.seq;
                state.revision = patch.revision;
            }
            LiveMessage::Connection(message) => {
                if let Some(result) = check_order(state, &message.boot_id, message.seq) {
                    return result;
                }
                state.connection.clone_from(&message.connection);
                state.stale = message.stale;
                state.last_sync_at.clone_from(&message.last_sync_at);
                state.seq = message.seq;
                state.revision = message.revision;
            }
            LiveMessage::Heartbeat(message) => {
                state.connection.clone_from(&message.connection);
                state.stale = message.stale;
                state.last_sync_at.clone_from(&message.last_sync_at);
            }
            LiveMessage::Snapshot(_) => {
                unreachable!("snapshots are handled before incremental updates")
            }
        }
        Applied::Patched
    }

    /// Zero before the first snapshot; use `snapshot()` to distinguish an uninitialized store.
    pub fn seq(&self) -> u64 {
        self.snapshot.as_ref().map_or(0, |state| state.seq)
    }

    pub fn boot_id(&self) -> Option<&str> {
        self.snapshot.as_ref().map(|state| state.boot_id.as_str())
    }

    pub fn connection(&self) -> Option<&Connection> {
        self.snapshot.as_ref().map(|state| &state.connection)
    }

    /// An uninitialized store is stale.
    pub fn stale(&self) -> bool {
        self.snapshot.as_ref().is_none_or(|state| state.stale)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.snapshot
            .as_ref()?
            .tasks
            .iter()
            .find(|task| task.id == id)
    }

    /// Current accepted state, including agents, counts, review, coordination and sync metadata.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }
}

fn check_order(state: &Snapshot, boot_id: &str, seq: u64) -> Option<Applied> {
    if boot_id != state.boot_id {
        Some(Applied::ResyncNeeded)
    } else if seq <= state.seq {
        Some(Applied::Ignored)
    } else if state.seq.checked_add(1) != Some(seq) {
        Some(Applied::ResyncNeeded)
    } else {
        None
    }
}

/// Active tasks first, then lifecycle rank, newest update, and id. Missing updates sort last.
pub fn live_rows(store: &LiveStore) -> Vec<&Task> {
    let Some(state) = store.snapshot() else {
        return Vec::new();
    };
    let mut rows: Vec<_> = state.tasks.iter().collect();
    rows.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.lifecycle.rank().cmp(&b.lifecycle.rank()))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    rows
}

/// Display fields for one plan. Missing optional values render as empty strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRow {
    pub id: String,
    pub state: String,
    pub state_label: String,
    pub project: String,
    pub revision: String,
    pub counts: String,
}

pub fn plan_rows(r: &PlansResponse) -> Vec<PlanRow> {
    let mut rows: Vec<_> = r
        .plans
        .iter()
        .map(|plan| PlanRow {
            id: plan.id.clone(),
            state: plan.state.clone(),
            state_label: plan.state_label.clone(),
            project: plan.project.clone().unwrap_or_default(),
            revision: plan.revision.to_string(),
            counts: plan.counts.as_ref().map_or_else(String::new, |counts| {
                if let Value::Object(counts) = counts {
                    // Sort explicitly: key order depends on serde_json's `preserve_order` feature,
                    // which other crates in the workspace (gpui-kit) may switch on.
                    let mut counts: Vec<_> = counts.iter().collect();
                    counts.sort_by(|a, b| a.0.cmp(b.0));
                    counts
                        .into_iter()
                        .map(|(key, value)| format!("{key}: {}", display_value(value)))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    display_value(counts)
                }
            }),
        })
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

/// Display fields for one assessment. Stages keep the server's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentRow {
    pub id: String,
    pub state: String,
    pub project: String,
    pub revision: String,
    pub stages: String,
}

/// Newest assessments first; missing timestamps sort last and equal timestamps sort by id.
pub fn assessment_rows(r: &AssessmentsResponse) -> Vec<AssessmentRow> {
    let mut assessments: Vec<_> = r.assessments.iter().collect();
    assessments.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    assessments
        .into_iter()
        .map(|assessment| AssessmentRow {
            id: assessment.id.clone(),
            state: assessment.state.clone(),
            project: assessment.project.clone().unwrap_or_default(),
            revision: assessment
                .revision
                .as_ref()
                .map_or_else(String::new, display_value),
            stages: assessment
                .stages
                .iter()
                .map(display_value)
                .collect::<Vec<_>>()
                .join(", "),
        })
        .collect()
}

fn display_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        _ => value.to_string(),
    }
}

/// Tracks notice ids for this session, including dismissed notices and ids absent from later polls.
#[derive(Debug, Default)]
pub struct NoticeTracker {
    seeded: bool,
    seen: HashSet<String>,
}

impl NoticeTracker {
    /// The first response seeds the tracker silently; later responses return only new alerts.
    pub fn update(&mut self, r: &NoticesResponse) -> Vec<Notice> {
        let seeded = self.seeded;
        self.seeded = true;
        r.notices
            .iter()
            .filter(|notice| self.seen.insert(notice.id.clone()) && seeded && !notice.dismissed)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests;
