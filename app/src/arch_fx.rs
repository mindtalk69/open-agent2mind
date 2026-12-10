//! Architecture effects model — GPUI-free (slice S4a).
//!
//! Interface fixed by the orchestrator; bodies are filled by the S4a worker. Ports the pure part of
//! agent2mind `public/arch-fx.js`: state-shift detection, value-change flashes (throttled), ripples,
//! and the ambient particle field. The S4b paint layer reads [`FxController::frame`] and draws it; it
//! never decides what is news. Same rule as the web: effects only react to real changes between two
//! settled snapshots of the same scope; a new scope (project switch) is a new picture, not news.
#![allow(dead_code, unused_variables)] // S4a removes `unused_variables`; S4b removes `dead_code`.

use std::collections::BTreeMap;

pub const FLASH_MS: f64 = 900.0;
pub const FLASH_GAP_MS: f64 = 400.0;
pub const SHIFT_MS: f64 = 950.0;
pub const MAX_RIPPLES: usize = 14;
pub const FRAME_MS: f64 = 1000.0 / 30.0;
/// Particles closer than this are linked (`reach` in `draw`).
pub const LINK_REACH: f32 = 118.0;

/// Colour role of a ripple, mapped to a theme token by the paint layer (`STATE_TOKENS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxTone {
    Running,
    Queued,
    Waiting,
    Completed,
    Failed,
    Idle,
}

/// `tokenForState`: running|dispatching → Running; verifying_assignment|queued|assigned → Queued;
/// cancelling|waiting|blocked|awaiting_review|awaiting_orchestrator|awaiting_human → Waiting;
/// completed → Completed; failed → Failed; cancelled → Idle; anything else → None (no ripple).
pub fn tone_for_state(state: &str) -> Option<FxTone> {
    todo!()
}

/// `isStateShift`: true only when both sides are known (`Some`) and differ. `Some("")` is a painted
/// "no task" and counts.
pub fn is_state_shift(prev: Option<&str>, next: Option<&str>) -> bool {
    todo!()
}

/// `shouldFlash`: true when there was no previous flash, else when `now - last_at >= gap`
/// (`gap` non-finite → [`FLASH_GAP_MS`]).
pub fn should_flash(last_at: Option<f64>, now: f64, gap: f64) -> bool {
    todo!()
}

/// Connection of the data source, as the fx layer sees it (`connection()` in the JS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxConnection {
    Connected,
    Polling,
    Stale,
    Disconnected,
    Unavailable,
}

/// `energyFor`: 0 for Disconnected|Unavailable|Stale; else `base + clamp(working, 0, 6) × 0.13`,
/// base 0.22 when Connected and 0.10 otherwise, rounded to 2 decimals.
pub fn energy_for(working: u32, connection: FxConnection) -> f32 {
    todo!()
}

/// `particleCount`: `round(max(0,w) × max(0,h) / 16000)` clamped to `[12, calm ? 36 : 72]`.
pub fn particle_count(width: f32, height: f32, calm: bool) -> usize {
    todo!()
}

/// `rippleReach`: `round(max(40, min(big ? 190 : 130, max(w,h) × (big ? 0.7 : 0.5))))`.
pub fn ripple_reach(width: f32, height: f32, big: bool) -> f32 {
    todo!()
}

/// One settled picture of the map, built by the view from the same data it paints.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxSnapshot {
    /// `scopeKey`: project + execution source; a different scope resets without effects.
    pub scope: String,
    /// Agent id → execution state string (`data-exec-state`), and the card centre/size in world px.
    pub agents: BTreeMap<String, FxAgent>,
    /// Value key → displayed text, e.g. `"<agent>|task"`, `"<agent>|model"`, `"shared|gate"`.
    /// A key whose text changes flashes (`RENDER_PARTS` / `RENDER_SHARED`).
    pub values: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxAgent {
    pub state: String,
    pub center: (f32, f32),
    pub size: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ripple {
    pub center: (f32, f32),
    pub tone: FxTone,
    pub born_ms: f64,
    /// 1100 ms when big (completed/failed), else 800 ms.
    pub life_ms: f64,
    pub reach: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    /// `tone: 'a'` (70 %) → true, `'b'` → false.
    pub primary: bool,
}

/// What the paint layer draws at one instant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxFrame {
    /// Value keys currently highlighted (flash active for [`FLASH_MS`]).
    pub flashing: Vec<String>,
    /// Agent ids whose panel shows the shift ring, with its tone (active for [`SHIFT_MS`]).
    pub shifting: Vec<(String, FxTone)>,
    /// Live ripples with progress `k = (now - born) / life` in `[0, 1)` and eased
    /// `1 - (1 - k)^3`, as `(ripple, k, eased)`.
    pub ripples: Vec<(Ripple, f32, f32)>,
    pub particles: Vec<Particle>,
    /// Particle pairs closer than [`LINK_REACH`] with alpha `(1 - d / LINK_REACH) × 0.16`.
    pub links: Vec<(usize, usize, f32)>,
    pub energy: f32,
    /// True when `energy == 0`: the field is drawn muted and still.
    pub frozen: bool,
    /// Scan band centre y while Connected and not frozen, else `None`.
    pub scan_y: Option<f32>,
}

/// Owns fx state across snapshots and frames. Deterministic: particles come from a seeded
/// xorshift RNG so tests can assert exact values.
pub struct FxController {
    seed: u64,
}

impl FxController {
    pub fn new(seed: u64) -> Self {
        todo!()
    }

    /// `commit`: compare `next` with the last committed snapshot. Same scope (and the last one had
    /// agents): every agent whose state shifted gets a shift ring and, when `tone_for_state` is
    /// `Some`, a ripple at its centre (big for completed/failed); every value key present in both
    /// whose text changed flashes, throttled per key by [`should_flash`]; `shared|*` keys are
    /// skipped when the number of shared keys changed. Different scope: store it, no effects.
    /// Ripples beyond [`MAX_RIPPLES`] drop the oldest. Returns how many effects started.
    pub fn commit(&mut self, next: FxSnapshot, now_ms: f64) -> usize {
        todo!()
    }

    /// Resize the field: reseeds to `particle_count(width, height, calm)` (keeping existing
    /// particles, truncating or appending new random ones).
    pub fn resize(&mut self, width: f32, height: f32, calm: bool) {
        todo!()
    }

    /// Advance and describe one frame. `step = min(3, elapsed / 16.7)`; particles move by
    /// `v × energy × step` and wrap at −10 / size + 10; the scan advances
    /// `0.5 × step × (0.6 + energy)` modulo `height + 260` and `scan_y = scan − 130`; expired
    /// flashes, shifts and ripples are dropped. `working` = agents actively working.
    pub fn frame(&mut self, now_ms: f64, working: u32, connection: FxConnection) -> FxFrame {
        todo!()
    }

    /// True while any flash, shift or ripple is live (the paint layer keeps requesting frames).
    pub fn is_animating(&self, now_ms: f64) -> bool {
        todo!()
    }

    /// Forget everything (motion turned off, view closed).
    pub fn clear(&mut self) {
        todo!()
    }
}
