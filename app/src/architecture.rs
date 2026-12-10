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
/// from `fleet` still gets a node with `sub: None`, tone `Idle`); one provider per distinct
/// `FleetRow.provider` of those agents (matched to `providers` by `id`; missing provider row gives tone `Idle`).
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
    let _ = (project, fleet, providers, notices);
    todo!("task oa2m-arch-model")
}

/// Layered layout, rows top to bottom: coordinators, lanes, agents, providers. Node size is fixed
/// (`NODE_W` x `NODE_H`), gaps `GAP_X`/`GAP_Y`. A row wider than `viewport_width` wraps into extra bands
/// directly below it. Rows are centered. No two placed rectangles overlap; output order follows
/// `graph.nodes`; result is deterministic.
pub fn layout(graph: &ArchGraph, viewport_width: f32) -> ArchLayout {
    let _ = (graph, viewport_width);
    todo!("task oa2m-arch-model")
}

pub const NODE_W: f32 = 168.0;
pub const NODE_H: f32 = 56.0;
pub const GAP_X: f32 = 24.0;
pub const GAP_Y: f32 = 56.0;
