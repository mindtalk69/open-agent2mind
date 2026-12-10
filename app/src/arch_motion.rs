//! Architecture packet motion — a GPUI-free port of agent2mind `public/arch-motion.js`.
//!
//! Interface fixed by the orchestrator (slice S3a); bodies are filled by the S3a worker.
//! This module is pure: no GPUI, no clock. Every time-dependent call takes `now_ms` so tests are
//! deterministic. The S3b paint layer (after S2) calls [`MotionController::frame`] each frame and
//! draws what it returns; animation never changes task state.
//!
//! Timing (visual only, never delays execution): sender ack 320 ms → packet travel 1000–1500 ms by
//! route length (ease `power1.inOut`) → recipient ack 650 ms; completion settle 1100 ms.
#![allow(dead_code, unused_variables)] // S3a removes `unused_variables`; S3b removes `dead_code`.

use crate::arch_model::RouteSeg;

pub const PACKET_MIN_MS: f64 = 1000.0;
pub const PACKET_MAX_MS: f64 = 1500.0;
pub const SENDER_MS: f64 = 320.0;
pub const RECIPIENT_MS: f64 = 650.0;
pub const SETTLE_MS: f64 = 1100.0;
pub const BURST_WINDOW_MS: f64 = 350.0;
pub const MAX_PACKETS_TOTAL: usize = 12;
pub const MAX_PACKETS_PER_EDGE: usize = 2;
pub const GHOSTS: usize = 5;
pub const GHOST_STEP: f32 = 0.022;
/// Offset of the soft trail behind the head, as a fraction of the route (`0.07` in JS).
pub const TRAIL_STEP: f32 = 0.07;
/// Fade-out at the end of travel (`0.16` s in JS), overlapping the last part of the travel.
pub const FADE_MS: f64 = 160.0;

/// `packetDuration`: 1000 + max(0, (len − 120) × 0.6), clamped to [1000, 1500], rounded.
/// Non-finite or non-positive length → 1000.
pub fn packet_duration(length_px: f32) -> f64 {
    todo!()
}

/// `ACTIVITY_LABELS` keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Queued,
    Working,
    Waiting,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
    Unknown,
}

impl Activity {
    /// `ACTIVITY_LABELS[...]`, e.g. `Unknown` → "State unknown".
    pub fn label(self) -> &'static str {
        todo!()
    }
}

/// Backend connection as `activityForTask` sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Connected,
    Disconnected,
    Unavailable,
}

/// `activityForTask(taskState, connection)`. `task_state` is the JS string (`"running"`, …);
/// `None` or an unknown string → `Idle`; an active state while disconnected/unavailable → `Unknown`.
pub fn activity_for_task(task_state: Option<&str>, connection: Connection) -> Activity {
    todo!()
}

/// The `fx` object the web code passes to `labelForFx` / `coalesceKey`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fx {
    /// `objective`, `orchestrator-dispatch`, `collab`, `assign`, `return`, `handoff`, `tool`,
    /// `complete`, `fail`, `output`, …
    pub kind: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub agent: Option<String>,
    pub task_id: Option<String>,
    pub retry: bool,
}

/// `labelForFx`; `None` (JS `null`) → "".
pub fn label_for_fx(fx: Option<&Fx>) -> &'static str {
    todo!()
}

/// `coalesceKey`; `None` → "".
pub fn coalesce_key(fx: Option<&Fx>) -> String {
    todo!()
}

/// `packetLabel(text, count)`: "" for empty text, `"text ×N"` for N > 1.
pub fn packet_label(text: &str, count: u32) -> String {
    todo!()
}

/// GSAP `power1.inOut` on t ∈ [0, 1] (quadratic in-out), clamped.
pub fn ease_power1_in_out(t: f32) -> f32 {
    todo!()
}

/// Total length of a route built by `arch_model::route_path` (lines + quadratic corners; a
/// quadratic's length may be approximated by ≥ 16 line samples).
pub fn route_length(route: &[RouteSeg]) -> f32 {
    todo!()
}

/// Point at fraction `q` ∈ [0, 1] of the route length (clamped), like SVG `getPointAtLength`.
/// Empty route → `None`.
pub fn point_at(route: &[RouteSeg], q: f32) -> Option<(f32, f32)> {
    todo!()
}

/// Opaque packet id, unique per controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PacketId(pub u64);

/// One `send(...)` call. Colors stay strings/tokens chosen by the paint layer.
#[derive(Clone, Debug, PartialEq)]
pub struct SendRequest {
    /// Budget/burst key (`edgeId` in JS, else `coalesce_key`).
    pub edge_key: String,
    /// Uncoalesced label (`label_for_fx`); the controller appends ` ×N` for bursts.
    pub label: String,
    /// Route length in px; travel time is `packet_duration(route_len)`.
    pub route_len: f32,
    pub reverse: bool,
    /// False when motion is off (reduced motion, hidden window, stale backend).
    pub motion: bool,
}

/// What `send` decided.
#[derive(Clone, Debug, PartialEq)]
pub enum SendOutcome {
    /// A packet will travel; the sender pulse starts now.
    Packet(PacketId),
    /// No packet (motion off, budget exhausted or zero-length route): sender pulse now, static
    /// link highlight, recipient ack after `ack_after_ms` (120 when motion is off, else `SENDER_MS`).
    Static { ack_after_ms: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacketPhase {
    /// 0 .. SENDER_MS after send: sender pulse, packet not yet visible.
    Sender,
    /// Travelling; `PacketFrame::progress` is eased.
    Travel,
    /// Landed: recipient ack for RECIPIENT_MS (the paint layer highlights the target node; the head
    /// is no longer drawn). The per-edge/total budget is released 200 ms after landing, as the JS
    /// timeline does (`duration + 0.2 s`); the frame is dropped after RECIPIENT_MS.
    Recipient,
}

/// Everything the paint layer needs for one packet in one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PacketFrame {
    pub id: PacketId,
    pub edge_key: String,
    pub phase: PacketPhase,
    /// Label with burst count, e.g. "Result ×3".
    pub label: String,
    /// Eased progress along the route in [0, 1], already reversed when `reverse` (head position q).
    pub head: f32,
    /// Trail position: `head ∓ TRAIL_STEP`, clamped, behind the head in travel direction.
    pub trail: f32,
    /// `GHOSTS` positions, ghost i at `head ∓ (i + 1) × GHOST_STEP`, clamped.
    pub ghosts: [f32; GHOSTS],
    /// Group opacity: 1, fading to 0 over the last `FADE_MS` of travel.
    pub opacity: f32,
}

/// Port of `createController()` without a DOM: budgets, bursts, lifecycle, cancellation.
#[derive(Debug, Default)]
pub struct MotionController {
    // Worker-defined private state (per-edge counts, total, burst windows, live packets, next id).
}

impl MotionController {
    pub fn new() -> Self {
        todo!()
    }

    /// `send(...)`: burst-count by `edge_key` within `BURST_WINDOW_MS`, enforce
    /// `MAX_PACKETS_TOTAL` / `MAX_PACKETS_PER_EDGE`, and schedule Sender → Travel → Recipient.
    pub fn send(&mut self, request: SendRequest, now_ms: f64) -> SendOutcome {
        todo!()
    }

    /// Advance to `now_ms`: release budgets that are due (exactly once), drop finished packets, and
    /// return the live packets ordered by id.
    pub fn frame(&mut self, now_ms: f64) -> Vec<PacketFrame> {
        todo!()
    }

    /// True while any packet is live (the paint layer keeps requesting frames only then).
    pub fn is_animating(&self) -> bool {
        todo!()
    }

    /// Live packets (all phases).
    pub fn live_count(&self) -> usize {
        todo!()
    }

    /// `cancelFor(predicate)`: remove matching packets and release their budget.
    pub fn cancel_for(&mut self, predicate: impl FnMut(&str) -> bool) {
        todo!()
    }

    /// `clear()`: cancel everything and forget burst windows.
    pub fn clear(&mut self) {
        todo!()
    }
}
