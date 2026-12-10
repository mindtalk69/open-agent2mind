//! Architecture map geometry — GPUI-free (slice S2a).
//!
//! Interface fixed by the orchestrator; bodies are filled by the S2a worker. Ports the geometry the
//! web view gets from CSS + `drawArchEdges` (agent2mind `public/app.js` L8576-8640): a command shell
//! on top (Orchestrator, Hermes, JEV, Reviewer side by side), the agent card grid below it, the review
//! gate under the grid, and two rounded routes per card (dispatch from Hermes, result to the gate).
//! Pixel numbers are world coordinates; the S2b view converts them to GPUI units and scrolls/scales.
#![allow(dead_code, unused_variables, unused_imports)] // S2a removes `unused_variables` and `unused_imports`; S2b removes `dead_code`.

use crate::arch_model::{MAP_CARD, MAP_GAP, MAP_PAD};

/// Fixed heights of the native map (the web measures the DOM; we fix them so layout is pure).
pub const COMMAND_H: f32 = 208.0;
pub const CARD_H: f32 = 176.0;
pub const GATE_H: f32 = 96.0;
pub const GATE_W: f32 = 360.0;
/// Vertical space between the command shell and the first card row (holds the dispatch bus at
/// `shell_bottom + BUS_DROP`), and between the last card row and the gate (holds the result bus).
pub const SHELL_GAP: f32 = 56.0;
pub const GATE_GAP: f32 = 56.0;
pub const BUS_DROP: f32 = 27.0;
pub const GATE_BUS_RISE: f32 = 28.0;
/// Corner radius passed to `arch_model::route_path` (JS `AM.routePath(points, 9)`).
pub const ROUTE_RADIUS: f32 = 9.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center_x(&self) -> f32 {
        todo!()
    }
    pub fn bottom(&self) -> f32 {
        todo!()
    }
    pub fn right(&self) -> f32 {
        todo!()
    }
}

/// The four command panels, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPanel {
    Orchestrator,
    Hermes,
    Jev,
    Reviewer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    /// Hermes → agent card (`archEdgeGroup('dispatch', …)`).
    Dispatch,
    /// Agent card → review gate (`archEdgeGroup('result', …)`).
    Result,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapEdge {
    pub kind: EdgeKind,
    /// Agent id the route belongs to.
    pub agent: String,
    /// Stable key, `"dispatch:<agent>"` / `"result:<agent>"` (used as the S3a motion edge key).
    pub key: String,
    /// Polyline corners exactly as `drawArchEdges` builds them (6 points), before rounding.
    pub points: Vec<(f32, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapLayout {
    pub width: f32,
    pub height: f32,
    pub cols: u32,
    /// The command shell spanning the four panels.
    pub shell: Rect,
    /// In `CommandPanel` order: Orchestrator, Hermes, Jev, Reviewer.
    pub panels: [(CommandPanel, Rect); 4],
    /// Agent cards in input order: (agent id, rect).
    pub cards: Vec<(String, Rect)>,
    pub gate: Rect,
    /// Two edges per card, dispatch then result, in card order. Empty when there are no cards.
    pub edges: Vec<MapEdge>,
    /// Edge label anchors: (`"assignment · Hermes"` anchor, `"result · review"` anchor), JS
    /// `(orX + 9, busY - 7)` and `(gateX + 9, gateBusY - 7)`. `None` when there are no cards.
    pub labels: Option<((f32, f32), (f32, f32))>,
}

/// Columns that fit `available_width`: the largest `cols ≥ 1` with
/// `MAP_PAD + cols × MAP_CARD + (cols − 1) × MAP_GAP + MAP_PAD ≤ available_width`, capped at
/// `card_count` (min 1). Non-finite width → 1.
pub fn fit_cols(available_width: f32, card_count: usize) -> u32 {
    todo!()
}

/// Lay out the map for `agents` (card order = input order) at `cols` columns.
///
/// - World width: `arch_model::map_world_width(cols) + MAP_PAD` (pad on both sides); height ends
///   `MAP_PAD` below the gate.
/// - Shell at (`MAP_PAD`, `MAP_PAD`), full inner width, `COMMAND_H` tall; the four panels split it
///   evenly with `MAP_GAP` between them.
/// - Card i at column `i % cols`, row `i / cols`: x = `MAP_PAD + col × (MAP_CARD + MAP_GAP)`,
///   y = `shell.bottom() + SHELL_GAP + row × (CARD_H + MAP_GAP)`, size `MAP_CARD × CARD_H`.
/// - Gate centred horizontally, `GATE_W × GATE_H`, `GATE_GAP` below the last card row (or below the
///   shell when there are no cards).
/// - Edges per card, JS `drawArchEdges` verbatim with `orX = hermes.center_x()`,
///   `shellBottom = shell.bottom()`, `busY = shellBottom + BUS_DROP`, `gateX = gate.center_x()`,
///   `gateBusY = gate.y − GATE_BUS_RISE`, `column = i % cols`:
///   dispatch `[(orX, shellBottom), (orX, busY), (channel, busY), (channel, rowTop), (cx, rowTop),
///   (cx, card.y)]` with `channel = max(13, card.x − 13 − column×2)`, `rowTop = card.y − 16`;
///   result `[(cx, bottom), (cx, bottom + 12), (rc, bottom + 12), (rc, gateBusY), (gateX, gateBusY),
///   (gateX, gate.y)]` with `rc = min(width − 13, card.right() + 13 + column×2)`.
pub fn layout_map(agents: &[&str], cols: u32) -> MapLayout {
    todo!()
}

/// The card or panel under a world point, for hit-testing clicks on the painted map.
#[derive(Clone, Debug, PartialEq)]
pub enum MapHit {
    Panel(CommandPanel),
    Card(String),
    Gate,
}

pub fn hit_test(layout: &MapLayout, x: f32, y: f32) -> Option<MapHit> {
    todo!()
}
