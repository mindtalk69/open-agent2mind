//! Architecture effects model — GPUI-free (slice S4a).
//!
//! Interface fixed by the orchestrator; bodies are filled by the S4a worker. Ports the pure part of
//! agent2mind `public/arch-fx.js`: state-shift detection, value-change flashes (throttled), ripples,
//! and the ambient particle field. The S4b paint layer reads [`FxController::frame`] and draws it; it
//! never decides what is news. Same rule as the web: effects only react to real changes between two
//! settled snapshots of the same scope; a new scope (project switch) is a new picture, not news.
#![allow(dead_code)] // S4b removes this once the paint layer uses the model.

use std::collections::BTreeMap;

pub const FLASH_MS: f64 = 900.0;
pub const FLASH_GAP_MS: f64 = 400.0;
pub const SHIFT_MS: f64 = 950.0;
pub const MAX_RIPPLES: usize = 14;
pub const FRAME_MS: f64 = 1000.0 / 30.0;
/// Particles closer than this are linked (`reach` in `draw`).
pub const LINK_REACH: f32 = 118.0;

/// Ripple lifetime: 1100 ms when big (completed/failed), else 800 ms.
const RIPPLE_BIG_MS: f64 = 1100.0;
const RIPPLE_MS: f64 = 800.0;

/// Fixed non-zero fallback for a zero seed (a zero state would stall xorshift64*).
const RNG_SEED_FALLBACK: u64 = 0x9E37_79B9_7F4A_7C15;
/// Multiplier of xorshift64*.
const RNG_MULTIPLIER: u64 = 0x2545_F491_4F6C_DD1D;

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
    match state {
        "running" | "dispatching" => Some(FxTone::Running),
        "verifying_assignment" | "queued" | "assigned" => Some(FxTone::Queued),
        "cancelling"
        | "waiting"
        | "blocked"
        | "awaiting_review"
        | "awaiting_orchestrator"
        | "awaiting_human" => Some(FxTone::Waiting),
        "completed" => Some(FxTone::Completed),
        "failed" => Some(FxTone::Failed),
        "cancelled" => Some(FxTone::Idle),
        _ => None,
    }
}

/// `isStateShift`: true only when both sides are known (`Some`) and differ. `Some("")` is a painted
/// "no task" and counts.
pub fn is_state_shift(prev: Option<&str>, next: Option<&str>) -> bool {
    matches!((prev, next), (Some(prev), Some(next)) if prev != next)
}

/// `shouldFlash`: true when there was no previous flash, else when `now - last_at >= gap`
/// (`gap` non-finite → [`FLASH_GAP_MS`]).
pub fn should_flash(last_at: Option<f64>, now: f64, gap: f64) -> bool {
    let gap = if gap.is_finite() { gap } else { FLASH_GAP_MS };
    match last_at {
        None => true,
        Some(last_at) => now - last_at >= gap,
    }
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
    if matches!(
        connection,
        FxConnection::Disconnected | FxConnection::Unavailable | FxConnection::Stale
    ) {
        return 0.0;
    }
    let base = if connection == FxConnection::Connected {
        0.22
    } else {
        0.10
    };
    ((base + working.min(6) as f32 * 0.13) * 100.0).round() / 100.0
}

/// `particleCount`: `round(max(0,w) × max(0,h) / 16000)` clamped to `[12, calm ? 36 : 72]`.
pub fn particle_count(width: f32, height: f32, calm: bool) -> usize {
    let area = width.max(0.0) as f64 * height.max(0.0) as f64;
    let count = (area / 16000.0).round();
    count.clamp(12.0, if calm { 36.0 } else { 72.0 }) as usize
}

/// `rippleReach`: `round(max(40, min(big ? 190 : 130, max(w,h) × (big ? 0.7 : 0.5))))`.
pub fn ripple_reach(width: f32, height: f32, big: bool) -> f32 {
    let side = width.max(height) as f64;
    let scaled = side * if big { 0.7 } else { 0.5 };
    let capped = scaled.min(if big { 190.0 } else { 130.0 });
    capped.max(40.0).round() as f32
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
    /// xorshift64* state, seeded from `seed`.
    rng: u64,
    /// Field size in world px (the wrap bounds); 0 until the first [`Self::resize`].
    width: f32,
    height: f32,
    /// Last committed snapshot; its empty `agents` suppress effects (first paint is not news).
    last: FxSnapshot,
    /// Value key → flash start, active for [`FLASH_MS`].
    flashes: BTreeMap<String, f64>,
    /// Agent id → (tone, ring start), active for [`SHIFT_MS`].
    shifts: BTreeMap<String, (FxTone, f64)>,
    /// Live ripples, oldest first.
    ripples: Vec<Ripple>,
    /// Value key → start of the last flash that actually began (the throttle, independent of
    /// flash expiry).
    last_flash: BTreeMap<String, f64>,
    particles: Vec<Particle>,
    /// Scan band position along y, `scan_y = scan − 130`.
    scan: f32,
    /// Time of the previous [`Self::frame`].
    last_frame: f64,
}

impl FxController {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            rng: if seed == 0 { RNG_SEED_FALLBACK } else { seed },
            width: 0.0,
            height: 0.0,
            last: FxSnapshot::default(),
            flashes: BTreeMap::new(),
            shifts: BTreeMap::new(),
            ripples: Vec::new(),
            last_flash: BTreeMap::new(),
            particles: Vec::new(),
            scan: 0.0,
            last_frame: 0.0,
        }
    }

    /// `commit`: compare `next` with the last committed snapshot. Same scope (and the last one had
    /// agents): every agent whose state shifted gets a shift ring and, when `tone_for_state` is
    /// `Some`, a ripple at its centre (big for completed/failed); every value key present in both
    /// whose text changed flashes, throttled per key by [`should_flash`]; `shared|*` keys are
    /// skipped when the number of shared keys changed. Different scope: store it, no effects.
    /// Ripples beyond [`MAX_RIPPLES`] drop the oldest. Returns how many effects started.
    pub fn commit(&mut self, next: FxSnapshot, now_ms: f64) -> usize {
        let mut started = 0;
        let same_scope = next.scope == self.last.scope && !self.last.agents.is_empty();
        if same_scope {
            for (id, agent) in &next.agents {
                let Some(before) = self.last.agents.get(id) else {
                    continue;
                };
                if !is_state_shift(Some(&before.state), Some(&agent.state)) {
                    continue;
                }
                let Some(tone) = tone_for_state(&agent.state) else {
                    continue;
                };
                self.shifts.insert(id.clone(), (tone, now_ms));
                started += 1;
                let big = agent.state == "completed" || agent.state == "failed";
                self.push_ripple(Ripple {
                    center: agent.center,
                    tone,
                    born_ms: now_ms,
                    life_ms: if big { RIPPLE_BIG_MS } else { RIPPLE_MS },
                    reach: ripple_reach(agent.size.0, agent.size.1, big),
                });
                started += 1;
            }
            let shared_before = self
                .last
                .values
                .keys()
                .filter(|key| key.starts_with("shared|"))
                .count();
            let shared_now = next
                .values
                .keys()
                .filter(|key| key.starts_with("shared|"))
                .count();
            for (key, text) in &next.values {
                if key.starts_with("shared|") && shared_before != shared_now {
                    continue;
                }
                let Some(before) = self.last.values.get(key) else {
                    continue;
                };
                if before == text
                    || !should_flash(self.last_flash.get(key).copied(), now_ms, FLASH_GAP_MS)
                {
                    continue;
                }
                self.last_flash.insert(key.clone(), now_ms);
                self.flashes.insert(key.clone(), now_ms);
                started += 1;
            }
        }
        self.last = next;
        started
    }

    /// Resize the field: reseeds to `particle_count(width, height, calm)` (keeping existing
    /// particles, truncating or appending new random ones).
    pub fn resize(&mut self, width: f32, height: f32, calm: bool) {
        self.width = width;
        self.height = height;
        let want = particle_count(width, height, calm);
        while self.particles.len() < want {
            let particle = self.spawn_particle();
            self.particles.push(particle);
        }
        self.particles.truncate(want);
    }

    /// Advance and describe one frame. `step = min(3, elapsed / 16.7)`; particles move by
    /// `v × energy × step` and wrap at −10 / size + 10; the scan advances
    /// `0.5 × step × (0.6 + energy)` modulo `height + 260` and `scan_y = scan − 130`; expired
    /// flashes, shifts and ripples are dropped. `working` = agents actively working.
    pub fn frame(&mut self, now_ms: f64, working: u32, connection: FxConnection) -> FxFrame {
        let energy = energy_for(working, connection);
        let frozen = energy == 0.0;
        let step = ((now_ms - self.last_frame) / 16.7).min(3.0) as f32;
        self.last_frame = now_ms;

        let (width, height) = (self.width, self.height);
        for particle in &mut self.particles {
            particle.x += particle.vx * energy * step;
            particle.y += particle.vy * energy * step;
            if particle.x < -10.0 {
                particle.x = width + 10.0;
            } else if particle.x > width + 10.0 {
                particle.x = -10.0;
            }
            if particle.y < -10.0 {
                particle.y = height + 10.0;
            } else if particle.y > height + 10.0 {
                particle.y = -10.0;
            }
        }

        let mut links = Vec::new();
        for (i, a) in self.particles.iter().enumerate() {
            for (j, b) in self.particles.iter().enumerate().skip(i + 1) {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let d2 = dx * dx + dy * dy;
                if d2 > LINK_REACH * LINK_REACH {
                    continue;
                }
                let alpha = (1.0 - d2.sqrt() / LINK_REACH) * 0.16;
                links.push((i, j, alpha));
            }
        }

        self.flashes.retain(|_, born| now_ms - *born < FLASH_MS);
        self.shifts.retain(|_, (_, born)| now_ms - *born < SHIFT_MS);
        self.ripples.retain(|r| now_ms - r.born_ms < r.life_ms);

        let ripples = self
            .ripples
            .iter()
            .map(|r| {
                let k = ((now_ms - r.born_ms) / r.life_ms) as f32;
                let eased = 1.0 - (1.0 - k).powi(3);
                (r.clone(), k, eased)
            })
            .collect();

        let scan_y = if !frozen && connection == FxConnection::Connected {
            self.scan = (self.scan + 0.5 * step * (0.6 + energy)) % (height + 260.0);
            Some(self.scan - 130.0)
        } else {
            None
        };

        FxFrame {
            flashing: self.flashes.keys().cloned().collect(),
            shifting: self
                .shifts
                .iter()
                .map(|(id, (tone, _))| (id.clone(), *tone))
                .collect(),
            ripples,
            particles: self.particles.clone(),
            links,
            energy,
            frozen,
            scan_y,
        }
    }

    /// True while any flash, shift or ripple is live (the paint layer keeps requesting frames).
    pub fn is_animating(&self, now_ms: f64) -> bool {
        self.flashes.values().any(|born| now_ms - born < FLASH_MS)
            || self
                .shifts
                .values()
                .any(|(_, born)| now_ms - born < SHIFT_MS)
            || self.ripples.iter().any(|r| now_ms - r.born_ms < r.life_ms)
    }

    /// Forget everything (motion turned off, view closed).
    pub fn clear(&mut self) {
        self.last = FxSnapshot::default();
        self.flashes.clear();
        self.shifts.clear();
        self.ripples.clear();
        self.last_flash.clear();
        self.particles.clear();
        self.scan = 0.0;
        self.last_frame = 0.0;
    }

    /// JS `ripple`: cap at [`MAX_RIPPLES`], dropping the oldest.
    fn push_ripple(&mut self, ripple: Ripple) {
        if self.ripples.len() >= MAX_RIPPLES {
            self.ripples.remove(0);
        }
        self.ripples.push(ripple);
    }

    /// One new ambient particle, distribution as `seed()` in the JS.
    fn spawn_particle(&mut self) -> Particle {
        Particle {
            x: (self.rand() * self.width as f64) as f32,
            y: (self.rand() * self.height as f64) as f32,
            vx: ((self.rand() - 0.5) * 0.6) as f32,
            vy: ((self.rand() - 0.5) * 0.6) as f32,
            r: (0.6 + self.rand() * 1.1) as f32,
            primary: self.rand() < 0.7,
        }
    }

    /// Uniform in [0, 1), 53 bits of the xorshift64* output.
    fn rand(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// xorshift64* (Vigna): three shifts, then a 64-bit multiply.
    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(RNG_MULTIPLIER)
    }
}
