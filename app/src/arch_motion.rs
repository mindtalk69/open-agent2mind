//! Architecture packet motion — a GPUI-free port of agent2mind `public/arch-motion.js`.
//!
//! Interface fixed by the orchestrator (slice S3a); bodies are filled by the S3a worker.
//! This module is pure: no GPUI, no clock. Every time-dependent call takes `now_ms` so tests are
//! deterministic. The S3b paint layer (after S2) calls [`MotionController::frame`] each frame and
//! draws what it returns; animation never changes task state.
//!
//! Timing (visual only, never delays execution): sender ack 320 ms → packet travel 1000–1500 ms by
//! route length (ease `power1.inOut`) → recipient ack 650 ms; completion settle 1100 ms.

use super::arch_model::RouteSeg;
use a2m_api::{Lifecycle, Task};
use std::collections::HashMap;

pub const PACKET_MIN_MS: f64 = 1000.0;
pub const PACKET_MAX_MS: f64 = 1500.0;
pub const SENDER_MS: f64 = 320.0;
pub const RECIPIENT_MS: f64 = 650.0;
/// The completion settle pulse (`execSettle`). The packet paint layer clears whole scopes with
/// `MotionController::clear`, so the fx layer (S4b) and the ported tests are its consumers.
#[allow(
    dead_code,
    reason = "fixed S3a interface item; the S3b paint path does not settle cards"
)]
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

// Quadratic corners are sampled with straight chords, matching SVG `getTotalLength`
// closely enough for the 1% tolerance in the plan; both length and pick use the same
// samples so a packet never jumps at a segment boundary.
const QUAD_SAMPLES: usize = 24;
/// The JS timeline releases its budget at `duration + 0.2 s` after the sender ack.
const BUDGET_RELEASE_MS: f64 = 200.0;

fn point_mix(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn chord(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    (dx * dx + dy * dy).sqrt()
}

fn quad_point(start: (f32, f32), control: (f32, f32), end: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * start.0 + 2.0 * u * t * control.0 + t * t * end.0,
        u * u * start.1 + 2.0 * u * t * control.1 + t * t * end.1,
    )
}

fn quad_length(start: (f32, f32), control: (f32, f32), end: (f32, f32)) -> f32 {
    let mut previous = start;
    let mut length = 0.0;
    for i in 1..=QUAD_SAMPLES {
        let point = quad_point(start, control, end, i as f32 / QUAD_SAMPLES as f32);
        length += chord(previous, point);
        previous = point;
    }
    length
}

// One live send: the sender pulse starts at `send_at`, the packet travels from
// `send_at + SENDER_MS`, and the budget frees at `land_at + BUDGET_RELEASE_MS`.
#[derive(Clone, Debug)]
struct Packet {
    id: PacketId,
    edge_key: String,
    label: String,
    send_at: f64,
    duration: f64,
    reverse: bool,
}

impl Packet {
    fn travel_at(&self) -> f64 {
        self.send_at + SENDER_MS
    }

    fn land_at(&self) -> f64 {
        self.travel_at() + self.duration
    }

    fn end_at(&self) -> f64 {
        self.land_at() + RECIPIENT_MS
    }

    fn release_at(&self) -> f64 {
        self.land_at() + BUDGET_RELEASE_MS
    }
}

fn frame_for(packet: &Packet, now_ms: f64) -> PacketFrame {
    let travel_at = packet.travel_at();
    let land_at = packet.land_at();
    let phase = if now_ms < travel_at {
        PacketPhase::Sender
    } else if now_ms < land_at {
        PacketPhase::Travel
    } else {
        PacketPhase::Recipient
    };

    let progress = if now_ms <= travel_at {
        0.0
    } else if now_ms >= land_at {
        1.0
    } else {
        ease_power1_in_out(((now_ms - travel_at) / packet.duration) as f32)
    };
    let head = if packet.reverse {
        1.0 - progress
    } else {
        progress
    };
    let behind = |offset: f32| {
        if packet.reverse {
            (head + offset).min(1.0)
        } else {
            (head - offset).max(0.0)
        }
    };
    let trail = behind(TRAIL_STEP);
    let mut ghosts = [0.0; GHOSTS];
    for (i, ghost) in ghosts.iter_mut().enumerate() {
        *ghost = behind((i + 1) as f32 * GHOST_STEP);
    }

    // JS fades the group over the last 160 ms with power1.out on opacity.
    let opacity = if now_ms < travel_at {
        1.0
    } else if now_ms >= land_at {
        0.0
    } else {
        let fade_start = land_at - FADE_MS;
        if now_ms <= fade_start {
            1.0
        } else {
            let t = ((now_ms - fade_start) / FADE_MS) as f32;
            (1.0 - t) * (1.0 - t)
        }
    };

    PacketFrame {
        id: packet.id,
        edge_key: packet.edge_key.clone(),
        phase,
        label: packet.label.clone(),
        head,
        trail,
        ghosts,
        opacity,
    }
}

/// `packetDuration`: 1000 + max(0, (len − 120) × 0.6), clamped to [1000, 1500], rounded.
/// Non-finite or non-positive length → 1000.
pub fn packet_duration(length_px: f32) -> f64 {
    if !length_px.is_finite() || length_px <= 0.0 {
        return PACKET_MIN_MS;
    }
    let grown = PACKET_MIN_MS + ((length_px as f64 - 120.0) * 0.6).max(0.0);
    grown.clamp(PACKET_MIN_MS, PACKET_MAX_MS).round()
}

/// `ACTIVITY_LABELS` keys. Native card states come from `arch_model::derive`, so the packet
/// paint path never maps activity itself; the fx layer (S4b) and the ported tests consume this.
#[allow(
    dead_code,
    reason = "fixed S3a interface item; consumed by the fx layer (S4b) and the ported tests"
)]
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
    #[allow(
        dead_code,
        reason = "fixed S3a interface item; consumed by the fx layer (S4b) and the ported tests"
    )]
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Queued => "Queued",
            Self::Working => "Working",
            Self::Waiting => "Waiting",
            Self::Cancelling => "Cancelling",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
            Self::Unknown => "State unknown",
        }
    }
}

/// Backend connection as `activityForTask` sees it.
#[allow(
    dead_code,
    reason = "fixed S3a interface item; consumed by the fx layer (S4b) and the ported tests"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Connected,
    Disconnected,
    Unavailable,
}

/// `activityForTask(taskState, connection)`. `task_state` is the JS string (`"running"`, …);
/// `None` or an unknown string → `Idle`; an active state while disconnected/unavailable → `Unknown`.
#[allow(
    dead_code,
    reason = "fixed S3a interface item; consumed by the fx layer (S4b) and the ported tests"
)]
pub fn activity_for_task(task_state: Option<&str>, connection: Connection) -> Activity {
    let Some(state) = task_state else {
        return Activity::Idle;
    };
    let active = matches!(state, "assigned" | "running" | "waiting" | "cancelling");
    if active
        && matches!(
            connection,
            Connection::Disconnected | Connection::Unavailable
        )
    {
        return Activity::Unknown;
    }
    match state {
        "queued" | "assigned" => Activity::Queued,
        "running" => Activity::Working,
        "waiting" => Activity::Waiting,
        "cancelling" => Activity::Cancelling,
        "completed" => Activity::Completed,
        "failed" => Activity::Failed,
        "cancelled" => Activity::Cancelled,
        _ => Activity::Idle,
    }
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

/// `effectsFor` (agent2mind `public/live-store.js` L314): the effects one task change produces.
/// No `next` change in lifecycle → only `verify` (lifecycle stays Verifying and `verification`
/// changed), else none. Otherwise: → Running: `assign`; Running → Waiting with
/// `source_kind == "session"`: `return`; → Completed: `return` + `complete`; → Failed: `return` +
/// `fail`; → Verifying | AwaitingReview | AwaitingOrchestrator | AwaitingHuman: `gate`. Every
/// effect carries `agent` and `task_id` from `next`. A dispatch request (Dispatching) sends nothing.
pub fn effects_for(old: Option<&Task>, next: &Task) -> Vec<Fx> {
    let mut effects = Vec::new();
    let before = old.map(|task| task.lifecycle);
    let after = next.lifecycle;
    if before == Some(after) {
        if after == Lifecycle::Verifying
            && old.is_some_and(|task| task.verification != next.verification)
        {
            effects.push(Fx {
                kind: "verify".to_owned(),
                agent: next.agent.clone(),
                task_id: Some(next.id.clone()),
                ..Fx::default()
            });
        }
        return effects;
    }
    let fx = |kind: &str| Fx {
        kind: kind.to_owned(),
        agent: next.agent.clone(),
        task_id: Some(next.id.clone()),
        ..Fx::default()
    };
    match after {
        Lifecycle::Running => effects.push(fx("assign")),
        // An interactive session back at its prompt: its turn returned.
        Lifecycle::Waiting
            if before == Some(Lifecycle::Running) && next.source_kind == "session" =>
        {
            effects.push(fx("return"))
        }
        Lifecycle::Completed => {
            effects.push(fx("return"));
            effects.push(fx("complete"));
        }
        Lifecycle::Failed => {
            effects.push(fx("return"));
            effects.push(fx("fail"));
        }
        Lifecycle::Verifying
        | Lifecycle::AwaitingReview
        | Lifecycle::AwaitingOrchestrator
        | Lifecycle::AwaitingHuman => effects.push(fx("gate")),
        // Dispatching (a mere dispatch request), Queued, Cancelling, … send nothing.
        _ => {}
    }
    effects
}

/// `labelForFx`; `None` (JS `null`) → "".
pub fn label_for_fx(fx: Option<&Fx>) -> &'static str {
    let Some(fx) = fx.filter(|fx| !fx.kind.is_empty()) else {
        return "";
    };
    match fx.kind.as_str() {
        "objective" => "Objective",
        "orchestrator-dispatch" => {
            if fx.to.as_deref() == Some("jev") {
                "Context"
            } else {
                "Objective"
            }
        }
        "collab" => {
            if fx.from.as_deref() == Some("jev") {
                "Decision"
            } else {
                "Routing check"
            }
        }
        "assign" => {
            if fx.retry {
                "Reassigning"
            } else {
                "Assigning task"
            }
        }
        "return" => "Result",
        "handoff" => "Handoff",
        "tool" => "Tool",
        _ => "",
    }
}

/// `coalesceKey`; `None` → "".
#[allow(
    dead_code,
    reason = "the paint layer bursts by edge id (`dispatch:<agent>`, matching execPulse); kept for API parity with the web and the ported tests"
)]
pub fn coalesce_key(fx: Option<&Fx>) -> String {
    let Some(fx) = fx.filter(|fx| !fx.kind.is_empty()) else {
        return String::new();
    };
    match fx.kind.as_str() {
        "orchestrator-dispatch" => format!("orch:{}", fx.to.as_deref().unwrap_or("")),
        "collab" => format!(
            "collab:{}>{}",
            fx.from.as_deref().unwrap_or(""),
            fx.to.as_deref().unwrap_or("")
        ),
        "assign" | "return" | "complete" | "fail" | "tool" | "handoff" => format!(
            "{}:{}",
            fx.kind,
            fx.agent.as_deref().or(fx.task_id.as_deref()).unwrap_or("")
        ),
        kind => kind.to_owned(),
    }
}

/// `packetLabel(text, count)`: "" for empty text, `"text ×N"` for N > 1.
pub fn packet_label(text: &str, count: u32) -> String {
    if text.is_empty() {
        return String::new();
    }
    if count > 1 {
        format!("{text} ×{count}")
    } else {
        text.to_owned()
    }
}

/// GSAP `power1.inOut` on t ∈ [0, 1] (quadratic in-out), clamped.
pub fn ease_power1_in_out(t: f32) -> f32 {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Total length of a route built by `arch_model::route_path` (lines + quadratic corners; a
/// quadratic's length may be approximated by ≥ 16 line samples).
pub fn route_length(route: &[RouteSeg]) -> f32 {
    let mut current = (0.0, 0.0);
    let mut total = 0.0;
    for segment in route {
        match *segment {
            RouteSeg::Move(x, y) => current = (x, y),
            RouteSeg::Line(x, y) => {
                let end = (x, y);
                total += chord(current, end);
                current = end;
            }
            RouteSeg::Quad(control, end) => {
                total += quad_length(current, control, end);
                current = end;
            }
        }
    }
    total
}

/// `point_at` with the route's length already known (`route_length(route)`).
pub fn point_at_len(route: &[RouteSeg], total: f32, q: f32) -> Option<(f32, f32)> {
    if route.is_empty() {
        return None;
    }
    if !total.is_finite() || total <= 0.0 {
        let mut current = (0.0, 0.0);
        for segment in route {
            match *segment {
                RouteSeg::Move(x, y) | RouteSeg::Line(x, y) => current = (x, y),
                RouteSeg::Quad(_, end) => current = end,
            }
        }
        return Some(current);
    }
    let q = if q.is_finite() {
        q.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut remaining = q * total;
    let mut current = (0.0, 0.0);
    for segment in route {
        match *segment {
            RouteSeg::Move(x, y) => current = (x, y),
            RouteSeg::Line(x, y) => {
                let end = (x, y);
                let length = chord(current, end);
                if remaining <= length {
                    let t = if length > 0.0 {
                        (remaining / length).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    return Some(point_mix(current, end, t));
                }
                remaining -= length;
                current = end;
            }
            RouteSeg::Quad(control, end) => {
                let length = quad_length(current, control, end);
                if remaining <= length {
                    let mut previous = current;
                    let mut walked = 0.0;
                    for i in 1..=QUAD_SAMPLES {
                        let sampled =
                            quad_point(current, control, end, i as f32 / QUAD_SAMPLES as f32);
                        let step = chord(previous, sampled);
                        if walked + step >= remaining {
                            let t = if step > 0.0 {
                                ((remaining - walked) / step).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            return Some(point_mix(previous, sampled, t));
                        }
                        walked += step;
                        previous = sampled;
                    }
                    return Some(previous);
                }
                remaining -= length;
                current = end;
            }
        }
    }

    Some(current)
}

/// Point at fraction `q` ∈ [0, 1] of the route length (clamped), like SVG `getPointAtLength`.
/// Empty route → `None`.
#[allow(dead_code, reason = "view uses point_at_len; ported tests use this")]
pub fn point_at(route: &[RouteSeg], q: f32) -> Option<(f32, f32)> {
    point_at_len(route, route_length(route), q)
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
    packets: Vec<Packet>,
    next_id: u64,
    last_at: HashMap<String, f64>,
    burst_count: HashMap<String, u32>,
}

impl MotionController {
    pub fn new() -> Self {
        Self {
            packets: Vec::new(),
            next_id: 0,
            last_at: HashMap::new(),
            burst_count: HashMap::new(),
        }
    }

    /// `send(...)`: burst-count by `edge_key` within `BURST_WINDOW_MS`, enforce
    /// `MAX_PACKETS_TOTAL` / `MAX_PACKETS_PER_EDGE`, and schedule Sender → Travel → Recipient.
    pub fn send(&mut self, request: SendRequest, now_ms: f64) -> SendOutcome {
        let count = self.burst(&request.edge_key, now_ms);
        let text = packet_label(&request.label, count);
        if !request.motion {
            return SendOutcome::Static {
                ack_after_ms: 120.0,
            };
        }
        if !request.route_len.is_finite() || request.route_len <= 0.0 {
            return SendOutcome::Static {
                ack_after_ms: SENDER_MS,
            };
        }
        let (total, on_edge) = self.usage(&request.edge_key, now_ms);
        if total >= MAX_PACKETS_TOTAL || on_edge >= MAX_PACKETS_PER_EDGE {
            return SendOutcome::Static {
                ack_after_ms: SENDER_MS,
            };
        }
        let id = PacketId(self.next_id);
        self.next_id += 1;
        self.packets.push(Packet {
            id,
            edge_key: request.edge_key,
            label: text,
            send_at: now_ms,
            duration: packet_duration(request.route_len),
            reverse: request.reverse,
        });
        SendOutcome::Packet(id)
    }

    /// Advance to `now_ms`: release budgets that are due (exactly once), drop finished packets, and
    /// return the live packets ordered by id.
    pub fn frame(&mut self, now_ms: f64) -> Vec<PacketFrame> {
        self.packets.retain(|packet| now_ms < packet.end_at());
        self.packets
            .iter()
            .map(|packet| frame_for(packet, now_ms))
            .collect()
    }

    /// True while any packet is live (the paint layer keeps requesting frames only then).
    pub fn is_animating(&self) -> bool {
        !self.packets.is_empty()
    }

    /// Live packets (all phases).
    #[allow(
        dead_code,
        reason = "read through the S3b test hook `live_packets` on the Architecture view"
    )]
    pub fn live_count(&self) -> usize {
        self.packets.len()
    }

    /// `cancelFor(predicate)`: remove matching packets and release their budget.
    #[allow(
        dead_code,
        reason = "the paint layer clears whole scopes with `clear` (project switch); kept as part of the fixed createController port"
    )]
    pub fn cancel_for(&mut self, predicate: impl FnMut(&str) -> bool) {
        let mut predicate = predicate;
        self.packets.retain(|packet| !predicate(&packet.edge_key));
    }

    /// `clear()`: cancel everything and forget burst windows.
    pub fn clear(&mut self) {
        self.packets.clear();
        self.last_at.clear();
        self.burst_count.clear();
    }
}

impl MotionController {
    // JS `burst`: same key within BURST_WINDOW_MS shares one representative count.
    fn burst(&mut self, key: &str, now_ms: f64) -> u32 {
        match self.last_at.get(key).copied() {
            Some(last) if now_ms - last < BURST_WINDOW_MS => {
                let next = self.burst_count.get(key).copied().unwrap_or(1) + 1;
                self.burst_count.insert(key.to_owned(), next);
                next
            }
            _ => {
                self.last_at.insert(key.to_owned(), now_ms);
                self.burst_count.insert(key.to_owned(), 1);
                1
            }
        }
    }

    // Budgets are derived from live packets still inside their release window, so
    // the 200 ms release can never fire twice (nor leave a stale count after cancel).
    fn usage(&self, key: &str, now_ms: f64) -> (usize, usize) {
        let mut total = 0;
        let mut on_edge = 0;
        for packet in &self.packets {
            if now_ms < packet.release_at() {
                total += 1;
                if packet.edge_key == key {
                    on_edge += 1;
                }
            }
        }
        (total, on_edge)
    }
}
