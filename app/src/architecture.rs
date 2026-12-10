//! Architecture graph model (plan `oa2m-arch`, slices A1+A2). Interface written by the orchestrator;
//! workers implement the bodies and must not change these signatures or types.
//!
//! GPUI-free and pure: the view calls [`build_graph`] with state selectors, then [`layout`] with the
//! canvas width. Fields the server does not send stay `None` and render as an em dash.

// The model is introduced before its view consumer.
#![allow(dead_code)]

use a2m_api::Notice;

use crate::state::{FleetRow, ProjectRow, ProviderRow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchNodeKind {
    Coordinator,
    Lane,
    Agent,
    Provider,
}

/// Same tone vocabulary as the web dashboard (`STATE_TONES`), reduced to what the data supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchTone {
    Idle,
    Running,
    Ok,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchNode {
    /// Domain id, stable across rebuilds: `coord:<name>`, `lane:<lane>`, `agent:<agent>`, `provider:<id>`.
    pub id: String,
    pub kind: ArchNodeKind,
    pub label: String,
    /// Second line on the node (model, provider label, ...), `None` when not sent.
    pub sub: Option<String>,
    pub tone: ArchTone,
    /// Red ring: an undismissed notice for this node (A2).
    pub ring: bool,
    /// Key/value rows for the detail panel; a missing value is `None` (rendered as an em dash).
    pub detail: Vec<(String, Option<String>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchEdge {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArchGraph {
    pub nodes: Vec<ArchNode>,
    pub edges: Vec<ArchEdge>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArchLayout {
    pub placed: Vec<Placed>,
    pub width: f32,
    pub height: f32,
}

/// Build the topology of one project.
///
/// Nodes: coordinators `coord:<project.orchestrator>`, `coord:hermes`, `coord:jev`; one lane per distinct
/// `FleetRow.lane` among the project's workers; one agent per name in `project.workers` (an agent missing
/// from `fleet` still gets a node with `sub: None`, tone `Idle`); one provider per distinct nonblank
/// `FleetRow.provider` of those agents (matched to `providers` by `id`; missing provider row gives tone `Idle`).
/// Agents are ordered by lane name ascending, then by `project.workers` order within a lane;
/// workers missing from `fleet` come last in worker order. Providers follow their first user in that
/// agent order. Lanes are ordered by name and show `1 agent` or `N agents` as their subtitle.
/// Empty or whitespace-only provider ids create no node or edge and yield a `None` Provider detail.
///
/// Edges (deduplicated, deterministic order): orchestrator -> hermes, orchestrator -> jev,
/// hermes -> each lane, lane -> each agent in it, agent -> its provider.
///
/// Tone: agent `busy` = Running, `ready && !busy` = Ok, `!ready` = Failed; lane = Running if any agent
/// runs, Failed if all agents are not ready, else Ok; provider `KeyState` Accepted = Ok, Rejected = Failed,
/// Unknown = Idle; coordinators = Idle (server sends no coordinator state).
/// Ring: a notice with `!dismissed`, `agent == Some(id)` on agent nodes, and
/// `project` either `None` or equal to `project.name`.
pub fn build_graph(
    project: &ProjectRow,
    fleet: &[FleetRow],
    providers: &[ProviderRow],
    notices: &[Notice],
) -> ArchGraph {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::state::{AgentStatus, KeyState};

    let mut seen_workers = BTreeSet::new();
    let mut workers: Vec<_> = project
        .workers
        .iter()
        .filter(|name| seen_workers.insert(name.as_str()))
        .map(|name| (name, fleet.iter().find(|row| &row.agent == name)))
        .collect();
    workers.sort_by_key(|(_, row)| (row.is_none(), row.map(|row| row.lane.as_str())));
    let mut lanes = BTreeMap::<&str, Vec<&FleetRow>>::new();
    let mut seen_providers = BTreeSet::new();
    let mut provider_ids = Vec::new();
    for (_, row) in &workers {
        if let Some(row) = row {
            lanes.entry(&row.lane).or_default().push(row);
            if !row.provider.trim().is_empty() && seen_providers.insert(row.provider.as_str()) {
                provider_ids.push(row.provider.as_str());
            }
        }
    }

    let mut graph = ArchGraph::default();
    let mut coordinators = BTreeSet::new();
    for (name, role) in [
        (project.orchestrator.as_str(), "Orchestrator"),
        ("hermes", "Context & dispatch"),
        ("jev", "Decision review"),
    ] {
        if coordinators.insert(name) {
            graph.nodes.push(ArchNode {
                id: format!("coord:{name}"),
                kind: ArchNodeKind::Coordinator,
                label: name.to_owned(),
                sub: None,
                tone: ArchTone::Idle,
                ring: false,
                detail: vec![("Role".into(), Some(role.into()))],
            });
        }
    }

    let mut edges = BTreeSet::new();
    let orchestrator = format!("coord:{}", project.orchestrator);
    edges.insert((orchestrator.clone(), "coord:hermes".into()));
    edges.insert((orchestrator, "coord:jev".into()));
    for (name, agents) in lanes {
        let id = format!("lane:{name}");
        edges.insert(("coord:hermes".into(), id.clone()));
        graph.nodes.push(ArchNode {
            id,
            kind: ArchNodeKind::Lane,
            label: name.to_owned(),
            sub: Some(format!(
                "{} {}",
                agents.len(),
                if agents.len() == 1 { "agent" } else { "agents" }
            )),
            tone: if agents.iter().any(|row| row.busy) {
                ArchTone::Running
            } else if agents.iter().all(|row| !row.ready) {
                ArchTone::Failed
            } else {
                ArchTone::Ok
            },
            ring: false,
            detail: vec![("Agents".into(), Some(agents.len().to_string()))],
        });
    }

    for (name, row) in workers {
        let id = format!("agent:{name}");
        let provider = row
            .map(|row| row.provider.as_str())
            .filter(|id| !id.trim().is_empty());
        if let Some(row) = row {
            edges.insert((format!("lane:{}", row.lane), id.clone()));
        }
        if let Some(provider) = provider {
            edges.insert((id.clone(), format!("provider:{provider}")));
        }
        graph.nodes.push(ArchNode {
            id,
            kind: ArchNodeKind::Agent,
            label: name.clone(),
            sub: row.map(|row| row.model.clone()),
            tone: match row {
                Some(row) if row.busy => ArchTone::Running,
                Some(row) if row.ready => ArchTone::Ok,
                Some(_) => ArchTone::Failed,
                None => ArchTone::Idle,
            },
            ring: notices.iter().any(|notice| {
                !notice.dismissed
                    && notice.agent.as_deref() == Some(name.as_str())
                    && notice
                        .project
                        .as_deref()
                        .is_none_or(|name| name == project.name)
            }),
            detail: vec![
                ("Model".into(), row.map(|row| row.model.clone())),
                ("Lane".into(), row.map(|row| row.lane.clone())),
                ("Provider".into(), provider.map(str::to_owned)),
                (
                    "Status".into(),
                    row.map(|row| {
                        match row.status {
                            AgentStatus::Ready => "Ready",
                            AgentStatus::ModelDrift => "Model drift",
                            AgentStatus::NeedsSetup => "Needs setup",
                        }
                        .into()
                    }),
                ),
            ],
        });
    }

    for id in provider_ids {
        let provider = providers.iter().find(|row| row.id == id);
        graph.nodes.push(ArchNode {
            id: format!("provider:{id}"),
            kind: ArchNodeKind::Provider,
            label: provider.map_or_else(|| id.to_owned(), |row| row.label.clone()),
            sub: None,
            tone: match provider.map(|row| &row.key_state) {
                Some(KeyState::Accepted) => ArchTone::Ok,
                Some(KeyState::Rejected) => ArchTone::Failed,
                Some(KeyState::Unknown) | None => ArchTone::Idle,
            },
            ring: false,
            detail: vec![
                (
                    "Key state".into(),
                    provider.map(|row| {
                        match row.key_state {
                            KeyState::Accepted => "Accepted",
                            KeyState::Rejected => "Rejected",
                            KeyState::Unknown => "Unknown",
                        }
                        .into()
                    }),
                ),
                (
                    "Endpoint".into(),
                    provider.and_then(|row| row.endpoint.clone()),
                ),
                (
                    "Last checked".into(),
                    provider.and_then(|row| row.last_checked.clone()),
                ),
                (
                    "Models".into(),
                    provider.map(|row| row.model_count.to_string()),
                ),
            ],
        });
    }

    graph.edges = edges
        .into_iter()
        .filter(|(from, to)| from != to)
        .map(|(from, to)| ArchEdge { from, to })
        .collect();
    graph
}

/// Layered layout, rows top to bottom: coordinators, lanes, agents, providers. Node size is fixed
/// (`NODE_W` x `NODE_H`), gaps `GAP_X`/`GAP_Y`. A row wider than `viewport_width` wraps into extra bands
/// directly below it. Rows are centered. No two placed rectangles overlap; output order follows
/// `graph.nodes`; result is deterministic.
pub fn layout(graph: &ArchGraph, viewport_width: f32) -> ArchLayout {
    if graph.nodes.is_empty() {
        return ArchLayout::default();
    }
    // A canvas narrower than one node must still fit its fixed-size rectangle.
    let width = if viewport_width.is_finite() {
        viewport_width.max(NODE_W)
    } else {
        NODE_W
    };
    let columns = (((width + GAP_X) / (NODE_W + GAP_X)).floor() as usize).max(1);
    let mut result = ArchLayout {
        placed: graph
            .nodes
            .iter()
            .map(|node| Placed {
                id: node.id.clone(),
                x: 0.0,
                y: 0.0,
                w: NODE_W,
                h: NODE_H,
            })
            .collect(),
        width,
        height: 0.0,
    };
    let mut y = 0.0;
    for kind in [
        ArchNodeKind::Coordinator,
        ArchNodeKind::Lane,
        ArchNodeKind::Agent,
        ArchNodeKind::Provider,
    ] {
        let row: Vec<_> = graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.kind == kind)
            .map(|(index, _)| index)
            .collect();
        for band in row.chunks(columns) {
            let band_width = band.len() as f32 * NODE_W + (band.len() - 1) as f32 * GAP_X;
            let start_x = (width - band_width) / 2.0;
            for (column, index) in band.iter().enumerate() {
                result.placed[*index].x = start_x + column as f32 * (NODE_W + GAP_X);
                result.placed[*index].y = y;
            }
            y += NODE_H + GAP_Y;
        }
    }
    result.height = y - GAP_Y;
    result
}

pub const NODE_W: f32 = 168.0;
pub const NODE_H: f32 = 56.0;
pub const GAP_X: f32 = 24.0;
pub const GAP_Y: f32 = 56.0;
