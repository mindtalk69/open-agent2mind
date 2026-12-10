//! Architecture map geometry — GPUI-free (slice S2a).
//!
//! Interface fixed by the orchestrator; bodies are filled by the S2a worker. Ports the geometry the
//! web view gets from CSS + `drawArchEdges` (agent2mind `public/app.js` L8576-8640): a command shell
//! on top (Orchestrator, Hermes, JEV, Reviewer side by side), the agent card grid below it, the review
//! gate under the grid, and two rounded routes per card (dispatch from Hermes, result to the gate).
//! Pixel numbers are world coordinates; the S2b view converts them to GPUI units and scrolls/scales.
#![allow(dead_code)] // S2b removes `dead_code`.

use crate::arch_model::{MAP_CARD, MAP_GAP, MAP_PAD, map_world_width};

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
        self.x + self.w / 2.0
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
}

fn contains(rect: &Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom()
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
    if !available_width.is_finite() {
        return 1;
    }
    let cap = card_count.max(1) as u32;
    let mut cols = 1;
    for candidate in 1..=cap {
        let need = MAP_PAD
            + candidate as f32 * MAP_CARD
            + candidate.saturating_sub(1) as f32 * MAP_GAP
            + MAP_PAD;
        if need <= available_width {
            cols = candidate;
        } else {
            break;
        }
    }
    cols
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
    let cols = cols.max(1);
    let width = map_world_width(cols) + MAP_PAD;
    let shell = Rect {
        x: MAP_PAD,
        y: MAP_PAD,
        w: width - 2.0 * MAP_PAD,
        h: COMMAND_H,
    };
    let panel_w = (shell.w - 3.0 * MAP_GAP) / 4.0;
    let kinds = [
        CommandPanel::Orchestrator,
        CommandPanel::Hermes,
        CommandPanel::Jev,
        CommandPanel::Reviewer,
    ];
    let panels: [(CommandPanel, Rect); 4] = std::array::from_fn(|i| {
        (
            kinds[i],
            Rect {
                x: shell.x + i as f32 * (panel_w + MAP_GAP),
                y: shell.y,
                w: panel_w,
                h: shell.h,
            },
        )
    });

    let mut cards: Vec<(String, Rect)> = Vec::with_capacity(agents.len());
    for (i, id) in agents.iter().enumerate() {
        let col = (i as u32 % cols) as f32;
        let row = (i as u32 / cols) as f32;
        cards.push((
            (*id).to_string(),
            Rect {
                x: MAP_PAD + col * (MAP_CARD + MAP_GAP),
                y: shell.bottom() + SHELL_GAP + row * (CARD_H + MAP_GAP),
                w: MAP_CARD,
                h: CARD_H,
            },
        ));
    }

    let content_bottom = cards
        .iter()
        .map(|(_, rect)| rect.bottom())
        .fold(shell.bottom(), f32::max);
    let gate = Rect {
        x: (width - GATE_W) / 2.0,
        y: content_bottom + GATE_GAP,
        w: GATE_W,
        h: GATE_H,
    };

    let or_x = panels[1].1.center_x();
    let shell_bottom = shell.bottom();
    let bus_y = shell_bottom + BUS_DROP;
    let gate_x = gate.center_x();
    let gate_bus_y = gate.y - GATE_BUS_RISE;
    let mut edges: Vec<MapEdge> = Vec::with_capacity(2 * cards.len());
    for (i, (id, card)) in cards.iter().enumerate() {
        let column = (i as u32 % cols) as f32;
        let cx = card.center_x();
        let channel = (card.x - 13.0 - column * 2.0).max(13.0);
        let row_top = card.y - 16.0;
        edges.push(MapEdge {
            kind: EdgeKind::Dispatch,
            agent: id.clone(),
            key: format!("dispatch:{id}"),
            points: vec![
                (or_x, shell_bottom),
                (or_x, bus_y),
                (channel, bus_y),
                (channel, row_top),
                (cx, row_top),
                (cx, card.y),
            ],
        });
        let bottom = card.bottom();
        let rc = (card.right() + 13.0 + column * 2.0).min(width - 13.0);
        edges.push(MapEdge {
            kind: EdgeKind::Result,
            agent: id.clone(),
            key: format!("result:{id}"),
            points: vec![
                (cx, bottom),
                (cx, bottom + 12.0),
                (rc, bottom + 12.0),
                (rc, gate_bus_y),
                (gate_x, gate_bus_y),
                (gate_x, gate.y),
            ],
        });
    }
    let labels = if cards.is_empty() {
        None
    } else {
        Some(((or_x + 9.0, bus_y - 7.0), (gate_x + 9.0, gate_bus_y - 7.0)))
    };

    MapLayout {
        width,
        height: gate.bottom() + MAP_PAD,
        cols,
        shell,
        panels,
        cards,
        gate,
        edges,
        labels,
    }
}

/// The card or panel under a world point, for hit-testing clicks on the painted map.
#[derive(Clone, Debug, PartialEq)]
pub enum MapHit {
    Panel(CommandPanel),
    Card(String),
    Gate,
}

pub fn hit_test(layout: &MapLayout, x: f32, y: f32) -> Option<MapHit> {
    for (kind, rect) in &layout.panels {
        if contains(rect, x, y) {
            return Some(MapHit::Panel(*kind));
        }
    }
    for (id, rect) in &layout.cards {
        if contains(rect, x, y) {
            return Some(MapHit::Card(id.clone()));
        }
    }
    if contains(&layout.gate, x, y) {
        return Some(MapHit::Gate);
    }
    None
}
