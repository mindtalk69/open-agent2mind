//! Architecture command map (oa2m-arch S2b): command panels, agent cards and the
//! review gate laid out by `arch_layout::layout_map` from `arch_model::derive`.
//!
//! Domain logic stays in `arch_model`/`arch_layout`; the view only maps data to elements.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use a2m_api::Task;
use gpui_kit::base::{ElementExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Selectable, StyledExt, Theme,
    button::Button,
    description_list::{DescriptionItem, DescriptionList},
    select::{Select, SelectEvent, SelectState},
    skeleton::Skeleton,
    v_flex,
};
use gpui_kit::{prelude::*, *};

#[cfg(not(test))]
use crate::arch_fx;
#[cfg(not(test))]
use crate::arch_layout;
#[cfg(not(test))]
use crate::arch_model;
#[cfg(not(test))]
use crate::arch_motion;
use crate::state::{AppState, ConnectionStatus, StateEvent};
#[cfg(not(test))]
use crate::theme::AppThemeExt;

// Shell integration tests include views/mod.rs without the root model modules.
#[cfg(test)]
#[path = "../arch_fx.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root arch modules."
)]
pub(crate) mod arch_fx;
#[cfg(test)]
#[path = "../arch_layout.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root arch modules."
)]
mod arch_layout;
#[cfg(test)]
#[path = "../arch_model.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root arch modules."
)]
mod arch_model;
#[cfg(test)]
#[path = "../arch_motion.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root arch modules."
)]
mod arch_motion;
#[cfg(test)]
#[path = "../theme.rs"]
#[allow(
    dead_code,
    clippy::duplicate_mod,
    reason = "Standalone view test crates do not all declare crate::theme; keep the token source shared."
)]
mod theme;
#[cfg(test)]
use theme::AppThemeExt;

use arch_layout::{CommandPanel, EdgeKind, ROUTE_RADIUS};
use arch_model::{AgentCard, ArchInput, CardState, RoleCard, RouteSeg};
pub(crate) use arch_model::{Freshness, Tone};

/// What the inspector shows: a command panel, an agent card, or the review gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    Panel(CommandPanel),
    Card(String),
    Gate,
}

impl Selection {
    /// Focus-map key, derived from the agent id / panel kind, never a list index.
    fn key(&self) -> String {
        match self {
            Selection::Panel(kind) => format!("panel-{}", panel_slug(*kind)),
            Selection::Card(id) => format!("card-{id}"),
            Selection::Gate => "gate".to_string(),
        }
    }

    /// Stable element id for the selectable surface.
    fn element_id(&self) -> String {
        match self {
            Selection::Panel(kind) => format!("arch-panel-{}", panel_slug(*kind)),
            Selection::Card(id) => format!("arch-card-{id}"),
            Selection::Gate => "arch-gate".to_string(),
        }
    }
}

pub(crate) fn panel_slug(kind: CommandPanel) -> &'static str {
    match kind {
        CommandPanel::Orchestrator => "orchestrator",
        CommandPanel::Hermes => "hermes",
        CommandPanel::Jev => "jev",
        CommandPanel::Reviewer => "reviewer",
    }
}

pub(crate) fn panel_name(kind: CommandPanel) -> &'static str {
    match kind {
        CommandPanel::Orchestrator => "Orchestrator",
        CommandPanel::Hermes => "Hermes",
        CommandPanel::Jev => "JEV",
        CommandPanel::Reviewer => "Reviewer",
    }
}

/// Freshness for `ArchInput` from connection state: `None` until the first live
/// snapshot exists, otherwise the status word paired with whether a sync time is known.
pub(crate) fn freshness_for(
    status: ConnectionStatus,
    has_snapshot: bool,
    synced: bool,
) -> Option<(Freshness, bool)> {
    if !has_snapshot {
        return None;
    }
    let freshness = match status {
        ConnectionStatus::Live | ConnectionStatus::Polling => Freshness::Live,
        ConnectionStatus::Stale => Freshness::Stale,
        ConnectionStatus::Connecting | ConnectionStatus::Reconnecting { .. } => {
            Freshness::Reconnecting
        }
        ConnectionStatus::Offline | ConnectionStatus::AuthFailed => Freshness::Disconnected,
    };
    Some((freshness, synced))
}

/// Web tone (`STATE_TONES`) to theme token. No raw hex/rgb: every tone reads a token.
pub(crate) fn tone_color(tone: Tone, theme: &Theme) -> Hsla {
    match tone {
        Tone::Cyan => theme.cyan,
        Tone::Violet => theme.magenta,
        Tone::Mint => theme.success,
        Tone::Amber => theme.warning,
        Tone::Coral => theme.danger,
        Tone::Idle => theme.muted_foreground,
    }
}

/// `FxTone` (`arch_fx`) to theme token, through the same [`tone_color`] mapping the
/// cards use. No raw hex/rgb here either.
pub(crate) fn fx_tone_color(tone: arch_fx::FxTone, theme: &Theme) -> Hsla {
    match tone {
        arch_fx::FxTone::Running => tone_color(Tone::Cyan, theme),
        arch_fx::FxTone::Queued => tone_color(Tone::Violet, theme),
        arch_fx::FxTone::Waiting => tone_color(Tone::Amber, theme),
        arch_fx::FxTone::Completed => tone_color(Tone::Mint, theme),
        arch_fx::FxTone::Failed => tone_color(Tone::Coral, theme),
        arch_fx::FxTone::Idle => tone_color(Tone::Idle, theme),
    }
}

/// App connection state as the fx field sees it.
pub(crate) fn fx_connection(status: ConnectionStatus) -> arch_fx::FxConnection {
    match status {
        ConnectionStatus::Live => arch_fx::FxConnection::Connected,
        ConnectionStatus::Polling
        | ConnectionStatus::Connecting
        | ConnectionStatus::Reconnecting { .. } => arch_fx::FxConnection::Polling,
        ConnectionStatus::Stale => arch_fx::FxConnection::Stale,
        ConnectionStatus::Offline => arch_fx::FxConnection::Disconnected,
        ConnectionStatus::AuthFailed => arch_fx::FxConnection::Unavailable,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// Animation clock in ms: monotonic, like `performance.now()`. A system clock
/// change must not stretch or cut short packets, ripples or flashes.
fn anim_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// One command panel's rendered fields: role name, state label, detail, accent tone.
struct PanelData {
    role: &'static str,
    state_label: String,
    tone: Tone,
    detail: String,
}

/// What the canvas paint closure draws for one live packet (S3b). Points are map
/// coordinates; colors are theme tokens resolved before the closure takes over.
struct PacketPaint {
    head: (f32, f32),
    trail: (f32, f32),
    ghosts: Vec<(f32, f32)>,
    head_color: Hsla,
    trail_color: Hsla,
    opacity: f32,
}

/// A packet label drawn as an absolutely positioned element beside the head
/// (only in the Travel phase; never on the canvas).
struct PacketLabel {
    x: f32,
    y: f32,
    label: String,
    opacity: f32,
}

/// One ambient field link as paint data (S4b-2), resolved to map points and a
/// theme token before the canvas closure takes over.
struct FieldLinkPaint {
    a: (f32, f32),
    b: (f32, f32),
    color: Hsla,
    alpha: f32,
}

/// One ambient field particle as paint data (S4b-2).
struct FieldParticlePaint {
    center: (f32, f32),
    radius: f32,
    color: Hsla,
}

/// The ambient scan band as paint data (S4b-2).
struct ScanPaint {
    y: f32,
    width: f32,
    color: Hsla,
    strength: f32,
}

/// A filled circle as a paint quad (packet heads and ghosts).
fn circle(center: Point<Pixels>, radius: Pixels, color: Hsla) -> PaintQuad {
    fill(
        Bounds::new(
            point(center.x - radius, center.y - radius),
            size(radius * 2.0, radius * 2.0),
        ),
        color,
    )
    .corner_radii(radius)
}

/// One fx ripple as paint data (S4b): points are map coordinates, the color is a
/// theme token resolved before the canvas closure takes over.
struct RipplePaint {
    center: (f32, f32),
    reach: f32,
    /// Ripple progress `k`, for the fading opacity.
    k: f32,
    eased: f32,
    color: Hsla,
}

/// One fx shift ring as paint data (S4b): the card rect (padded outward so the
/// stroke clears the card surface) and the tone token.
struct RingPaint {
    rect: arch_layout::Rect,
    color: Hsla,
}

pub struct ArchitectureView {
    state: Entity<AppState>,
    project: Entity<SelectState<Vec<SharedString>>>,
    project_name: Option<SharedString>,
    view: arch_model::ArchView,
    layout: arch_layout::MapLayout,
    /// Rounded route and its length per edge key; rebuilt only when the layout is.
    routes: HashMap<String, (Rc<[RouteSeg]>, f32)>,
    selection: Option<Selection>,
    focus: BTreeMap<String, FocusHandle>,
    canvas_width: f32,
    narrow: bool,
    /// S3b packet motion: the packet controller, the last task state seen per id
    /// and the project they were seen in, plus static-ack highlights (edge key →
    /// the wall-clock time they end).
    motion: arch_motion::MotionController,
    seen: HashMap<String, Task>,
    seen_scope: Option<String>,
    acks: HashMap<String, f64>,
    /// S4b fx: state rings, ripples and value flashes. `fx_scope` mirrors
    /// `seen_scope`: a project switch is a new picture, so live effects go.
    fx: arch_fx::FxController,
    fx_scope: Option<String>,
    fx_tick: Option<gpui_kit::Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl ArchitectureView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let subscriptions = vec![
            cx.subscribe(
                &project,
                |this, _, event: &SelectEvent<Vec<SharedString>>, cx| {
                    let SelectEvent::Confirm(name) = event;
                    if let Some(name) = name
                        && this.project_name.as_ref() != Some(name)
                    {
                        this.project_name = Some(name.clone());
                        this.rebuild(cx);
                    }
                },
            ),
            cx.subscribe_in(state, window, |this, _, _: &StateEvent, window, cx| {
                this.refresh(window, cx);
            }),
        ];
        let mut this = Self {
            state: state.clone(),
            project,
            project_name: None,
            view: arch_model::ArchView {
                title: String::new(),
                subtitle: String::new(),
                stage: arch_model::Stage {
                    key: "observe",
                    label: "Observing".to_string(),
                    tone: Tone::Cyan,
                    step: 0,
                    active: false,
                    error: false,
                },
                objective: String::new(),
                summary_text: String::new(),
                cards: Vec::new(),
                availability: arch_model::Availability::default(),
                execution: None,
                tasks: Vec::new(),
                hermes: arch_model::Hermes {
                    card: RoleCard {
                        role: "hermes",
                        role_detail: "",
                        state: String::new(),
                        state_label: String::new(),
                        tone: Tone::Idle,
                        active: false,
                        detail: String::new(),
                        observed: false,
                    },
                    order: Vec::new(),
                    returns: Vec::new(),
                    tasks: Vec::new(),
                    assigned_count: 0,
                    running_count: 0,
                },
                jev: RoleCard {
                    role: "jev",
                    role_detail: "",
                    state: String::new(),
                    state_label: String::new(),
                    tone: Tone::Idle,
                    active: false,
                    detail: String::new(),
                    observed: false,
                },
                reviewer: RoleCard {
                    role: "reviewer",
                    role_detail: "",
                    state: String::new(),
                    state_label: String::new(),
                    tone: Tone::Idle,
                    active: false,
                    detail: String::new(),
                    observed: false,
                },
                collaboration: arch_model::Collaboration {
                    live: false,
                    label: "no observed exchange".to_string(),
                    detail: String::new(),
                    summary: String::new(),
                },
                blockers: Vec::new(),
                handoffs: Vec::new(),
                exception: arch_model::Exception::default(),
                overall: arch_model::Overall {
                    label: "Ready".to_string(),
                    tone: Tone::Mint,
                    detail: String::new(),
                },
                active: false,
            },
            layout: arch_layout::layout_map(&[], 1),
            routes: HashMap::new(),
            selection: None,
            focus: BTreeMap::new(),
            canvas_width: 1200.,
            narrow: true,
            motion: arch_motion::MotionController::new(),
            seen: HashMap::new(),
            seen_scope: None,
            acks: HashMap::new(),
            fx: arch_fx::FxController::new(0xA2),
            fx_scope: None,
            fx_tick: None,
            _subscriptions: subscriptions,
        };
        this.refresh(window, cx);
        this
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<SharedString> = self
            .state
            .read(cx)
            .projects()
            .iter()
            .map(|project| project.name.clone().into())
            .collect();
        self.project_name = self
            .project_name
            .take()
            .filter(|name| names.contains(name))
            .or_else(|| names.first().cloned());
        self.project.update(cx, |select, cx| {
            select.set_items(names, window, cx);
            if let Some(name) = &self.project_name {
                select.set_selected_value(name, window, cx);
            }
            cx.notify();
        });
        self.rebuild(cx);
    }

    fn derive_map(&self, cx: &Context<Self>) -> (arch_model::ArchView, arch_layout::MapLayout) {
        let state = self.state.read(cx);
        let tasks = state.runs();
        let freshness = freshness_for(
            state.status(),
            state.has_live_snapshot(),
            state.last_sync_at().is_some(),
        );
        // `state` (the /api/state document) and `tasks` borrow the read guard; both are
        // consumed by `derive` before the guard is released at the end of this fn.
        let input = ArchInput {
            state: state.raw_state(),
            tasks: &tasks,
            coordination: state.live_coordination(),
            project: self.project_name.as_deref(),
            freshness,
            now_ms: now_ms(),
        };
        let view = arch_model::derive(input);
        let ids: Vec<&str> = view.cards.iter().map(|card| card.id.as_str()).collect();
        let cols = arch_layout::fit_cols(self.canvas_width, ids.len());
        let layout = arch_layout::layout_map(&ids, cols);
        (view, layout)
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let (view, layout) = self.derive_map(cx);
        self.view = view;
        self.layout = layout;
        self.routes = self
            .layout
            .edges
            .iter()
            .map(|edge| {
                let route: Rc<[RouteSeg]> =
                    arch_model::route_path(&edge.points, ROUTE_RADIUS).into();
                let len = arch_motion::route_length(route.as_ref());
                (edge.key.clone(), (route, len))
            })
            .collect();
        self.observe_motion(cx);
        // S4b: commit the settled picture to the fx layer. A project switch is a
        // new picture, not news (same rule as the packets), so live effects go
        // before the new scope's snapshot lands.
        if self.fx_scope.as_deref() != self.project_name.as_deref() {
            self.fx.clear();
            self.fx_scope = self.project_name.as_ref().map(|name| name.to_string());
        }
        self.fx.resize(self.layout.width, self.layout.height, false);
        self.fx.commit(self.fx_snapshot(), anim_ms());
        self.selection = self.selection.take().filter(|selected| match selected {
            Selection::Card(id) => self.view.cards.iter().any(|card| &card.id == id),
            Selection::Panel(_) | Selection::Gate => true,
        });
        let mut keys = vec![
            "panel-orchestrator".to_string(),
            "panel-hermes".to_string(),
            "panel-jev".to_string(),
            "panel-reviewer".to_string(),
            "gate".to_string(),
        ];
        keys.extend(
            self.view
                .cards
                .iter()
                .map(|card| format!("card-{}", card.id)),
        );
        self.focus.retain(|key, _| keys.contains(key));
        for key in keys {
            self.focus
                .entry(key)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
        cx.notify();
    }

    /// S3b: feed task changes into the motion controller (web `execAnimate`/`execPulse`).
    /// Only lifecycle changes are news. The first look at a project — the initial
    /// snapshot or a project switch — is snapshot history: it just records tasks and
    /// `motion.clear()`s, so no stray packets survive a switch. `assign` travels the
    /// `dispatch:<agent>` edge and `return` the `result:<agent>` edge, skipped when
    /// that edge is not in the layout; `complete`/`fail` settle through the fx layer
    /// and `gate`/`verify` never travel (the web view sends nothing for them either).
    fn observe_motion(&mut self, cx: &mut Context<Self>) {
        let tasks: Vec<Task> = self.state.read(cx).runs().into_iter().cloned().collect();
        self.observe_tasks(tasks, !cx.reduce_motion());
    }

    /// The pure half of [`Self::observe_motion`]: diff `tasks` (the feed's tasks) against
    /// what was seen and send packets. `motion` is false under reduced motion. Every task is
    /// remembered, carded or not: a card that appears later (the state document arriving after
    /// the live snapshot) must not turn its agent's existing tasks into news. Only agents with
    /// a route in the layout send.
    fn observe_tasks(&mut self, tasks: Vec<Task>, motion: bool) {
        let now = anim_ms();
        if self.seen_scope.as_deref() != self.project_name.as_deref() {
            // A new scope is a new picture, not news (same rule as the web fx layer).
            self.seen = tasks
                .into_iter()
                .map(|task| (task.id.clone(), task))
                .collect();
            self.motion.clear();
            self.acks.clear();
            self.seen_scope = self.project_name.as_ref().map(|name| name.to_string());
            return;
        }
        for task in &tasks {
            let in_scope = self.project_name.is_none()
                || task.project.as_deref() == self.project_name.as_deref();
            if in_scope {
                let agent = task.agent.as_deref().unwrap_or_default();
                for fx in arch_motion::effects_for(self.seen.get(&task.id), task) {
                    let edge_key = match fx.kind.as_str() {
                        "assign" => format!("dispatch:{agent}"),
                        "return" => format!("result:{agent}"),
                        _ => continue,
                    };
                    if !self.layout.edges.iter().any(|edge| edge.key == edge_key) {
                        continue;
                    }
                    let Some((_, route_len)) = self.routes.get(&edge_key) else {
                        continue;
                    };
                    let request = arch_motion::SendRequest {
                        edge_key: edge_key.clone(),
                        label: arch_motion::label_for_fx(Some(&fx)).to_owned(),
                        route_len: *route_len,
                        reverse: false,
                        motion,
                    };
                    // A static outcome keeps the edge highlighted until the ack lands.
                    if let arch_motion::SendOutcome::Static { ack_after_ms } =
                        self.motion.send(request, now)
                    {
                        self.acks.insert(edge_key, now + ack_after_ms);
                    }
                }
            }
            self.seen.insert(task.id.clone(), task.clone());
        }
        // Tasks that left the feed are history.
        let present: HashSet<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
        self.seen.retain(|id, _| present.contains(id.as_str()));
        self.acks.retain(|_, until| *until > now);
    }

    /// Test hook (S3b): feed tasks as the live feed would, without a feed. Same rules as a
    /// state change, motion allowed.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn observe_runs(&mut self, tasks: Vec<Task>) {
        self.observe_tasks(tasks, true);
    }

    /// Test hook (S3b): how many packets are live right now, across all phases.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn live_packets(&self) -> usize {
        self.motion.live_count()
    }

    /// Test hook (S3b): edge keys of the live packets, in send order.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn live_packet_edges(&mut self) -> Vec<String> {
        self.motion
            .frame(anim_ms())
            .into_iter()
            .map(|frame| frame.edge_key)
            .collect()
    }

    /// Test hook (S5): number of cached rounded routes.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn cached_routes(&self) -> usize {
        self.routes.len()
    }

    /// Test hook (S5): number of layout edges.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn layout_edge_count(&self) -> usize {
        self.layout.edges.len()
    }

    /// S4b: the settled fx picture of the map, built from the same layout and
    /// cards the view paints — scope, per-agent execution state/centre/size and
    /// the displayed task/model values.
    fn fx_snapshot(&self) -> arch_fx::FxSnapshot {
        let mut agents = BTreeMap::new();
        let mut values = BTreeMap::new();
        for (id, rect) in &self.layout.cards {
            let Some(card) = self.view.cards.iter().find(|card| &card.id == id) else {
                continue;
            };
            agents.insert(
                id.clone(),
                arch_fx::FxAgent {
                    state: card.state.label().to_lowercase(),
                    center: (rect.center_x(), rect.y + rect.h / 2.0),
                    size: (rect.w, rect.h),
                },
            );
            values.insert(format!("{id}|task"), card.task.clone());
            values.insert(
                format!("{id}|model"),
                card.model.clone().unwrap_or_default(),
            );
        }
        let roster: Vec<&str> = self
            .layout
            .cards
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        arch_fx::FxSnapshot {
            scope: format!(
                "{}|{}",
                self.project_name.as_deref().unwrap_or(""),
                roster.join(",")
            ),
            agents,
            values,
        }
    }

    /// Test hook (S4b): commit a snapshot from the current layout with these agent
    /// states and the current values, as a state change would.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn fx_commit_states(&mut self, states: Vec<(String, String)>) {
        let mut snapshot = self.fx_snapshot();
        for (id, state) in states {
            if let Some(agent) = snapshot.agents.get_mut(&id) {
                agent.state = state;
            }
        }
        self.fx.commit(snapshot, anim_ms());
    }

    /// Test hook (S4b): live fx right now as `(ripples, shifting, flashing)`.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn fx_counts(&mut self, cx: &App) -> (usize, usize, usize) {
        let working = self
            .view
            .cards
            .iter()
            .filter(|card| card.state == CardState::Running)
            .count() as u32;
        let connection = fx_connection(self.state.read(cx).status());
        let frame = self.fx.frame(anim_ms(), working, connection);
        (
            frame.ripples.len(),
            frame.shifting.len(),
            frame.flashing.len(),
        )
    }

    /// Test hook (S4b-2): live ambient field as `(particles, links, energy, frozen)`.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn fx_field(&mut self, cx: &App) -> (usize, usize, f32, bool) {
        let working = self
            .view
            .cards
            .iter()
            .filter(|card| card.state == CardState::Running)
            .count() as u32;
        let connection = fx_connection(self.state.read(cx).status());
        let frame = self.fx.frame(anim_ms(), working, connection);
        (
            frame.particles.len(),
            frame.links.len(),
            frame.energy,
            frame.frozen,
        )
    }

    /// Test hook (S4b-2): whether a throttled fx frame tick is pending.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn fx_frame_pending(&self) -> bool {
        self.fx_tick.is_some()
    }

    /// Test hook (S4b): the current fx snapshot scope key.
    #[cfg(test)]
    #[allow(dead_code, reason = "Only the architecture_view tests call this hook.")]
    pub(crate) fn fx_scope_key(&self) -> String {
        self.fx_snapshot().scope
    }

    fn panel_data(&self, kind: CommandPanel) -> PanelData {
        match kind {
            CommandPanel::Orchestrator => PanelData {
                role: panel_name(kind),
                state_label: self.view.stage.label.clone(),
                tone: self.view.stage.tone,
                detail: self.view.objective.clone(),
            },
            CommandPanel::Hermes => {
                let card = &self.view.hermes.card;
                PanelData {
                    role: panel_name(kind),
                    state_label: card.state_label.clone(),
                    tone: card.tone,
                    detail: card.detail.clone(),
                }
            }
            CommandPanel::Jev => {
                let card = &self.view.jev;
                PanelData {
                    role: panel_name(kind),
                    state_label: card.state_label.clone(),
                    tone: card.tone,
                    detail: card.detail.clone(),
                }
            }
            CommandPanel::Reviewer => {
                let card = &self.view.reviewer;
                PanelData {
                    role: panel_name(kind),
                    state_label: card.state_label.clone(),
                    tone: card.tone,
                    detail: card.detail.clone(),
                }
            }
        }
    }

    fn render_panel(&self, kind: CommandPanel, cx: &Context<Self>) -> Button {
        let data = self.panel_data(kind);
        let selection = Selection::Panel(kind);
        let selected = self.selection.as_ref() == Some(&selection);
        let accent = tone_color(data.tone, cx.theme());
        let focus = self.focus[&selection.key()].clone();
        Button::new(SharedString::from(selection.element_id()))
            .track_focus(&focus)
            .accessibility_label(data.role)
            .selected(selected)
            .rounded(cx.radius_sm())
            .bg(if selected {
                cx.theme().list_active
            } else {
                cx.theme().group_box
            })
            .border_color(if selected { accent } else { cx.theme().border })
            .on_click(cx.listener({
                let selection = selection.clone();
                let focus = focus.clone();
                move |this, _, window: &mut Window, cx: &mut Context<Self>| {
                    focus.focus(window, cx);
                    this.selection = Some(selection.clone());
                    cx.notify();
                }
            }))
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .text_color(accent)
                            .child(data.role)
                            .test_text(data.role),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(cx.theme().foreground)
                            .child(data.state_label.clone())
                            .test_text(data.state_label.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(data.detail.clone()),
                    ),
            )
    }

    fn render_card(
        &self,
        card: &AgentCard,
        flashing: &HashSet<String>,
        cx: &Context<Self>,
    ) -> Button {
        let selection = Selection::Card(card.id.clone());
        let selected = self.selection.as_ref() == Some(&selection);
        let accent = tone_color(card.state.tone(), cx.theme());
        let focus = self.focus[&selection.key()].clone();
        let model = card.model.clone().unwrap_or_else(|| "—".to_string());
        let mut column = v_flex().w_full().min_w_0().gap_1().child(
            div()
                .text_sm()
                .font_medium()
                .truncate()
                .text_color(accent)
                .child(card.id.clone())
                .test_text(card.id.clone()),
        );
        // A value whose fx key is flashing (task or model text just changed) is
        // shown in the primary tone until the flash ends.
        for (key, value) in [
            (None, card.lane.clone()),
            (Some(format!("{}|model", card.id)), model),
            (None, card.state.label().to_string()),
            (Some(format!("{}|task", card.id)), card.task.clone()),
        ] {
            let color = if key.is_some_and(|key| flashing.contains(&key)) {
                cx.theme().primary
            } else {
                cx.theme().muted_foreground
            };
            column = column.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(color)
                    .child(value.clone())
                    .test_text(value),
            );
        }
        if !card.reason.is_empty() {
            column = column.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(cx.theme().warning)
                    .child(card.reason.clone()),
            );
        }
        if let Some(progress) = &card.progress {
            column = column.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(progress.label.clone()),
            );
        }
        Button::new(SharedString::from(selection.element_id()))
            .track_focus(&focus)
            .accessibility_label(format!("{} · {}", card.id, card.state.label()))
            .selected(selected)
            .rounded(cx.radius_sm())
            .bg(if selected {
                cx.theme().list_active
            } else {
                cx.theme().group_box
            })
            .border_color(if selected { accent } else { cx.theme().border })
            .on_click(cx.listener({
                let selection = selection.clone();
                let focus = focus.clone();
                move |this, _, window: &mut Window, cx: &mut Context<Self>| {
                    focus.focus(window, cx);
                    this.selection = Some(selection.clone());
                    cx.notify();
                }
            }))
            .child(column)
    }

    fn render_gate(&self, cx: &Context<Self>) -> Button {
        let selected = self.selection.as_ref() == Some(&Selection::Gate);
        let accent = tone_color(self.view.reviewer.tone, cx.theme());
        let focus = self.focus["gate"].clone();
        let mut column = v_flex().w_full().min_w_0().gap_1().child(
            div()
                .text_sm()
                .font_medium()
                .truncate()
                .text_color(accent)
                .child("Review gate")
                .test_text("Review gate"),
        );
        column = column.child(
            div()
                .text_xs()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(self.view.reviewer.state_label.clone())
                .test_text(self.view.reviewer.state_label.clone()),
        );
        if let Some(execution) = &self.view.execution {
            let awaiting = execution.scope.awaiting_review
                + execution.scope.awaiting_orchestrator
                + execution.scope.awaiting_human;
            let label = format!("{awaiting} awaiting review",);
            column = column.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(label.clone())
                    .test_text(label),
            );
        }
        Button::new("arch-gate")
            .track_focus(&focus)
            .accessibility_label("Review gate")
            .selected(selected)
            .rounded(cx.radius_sm())
            .bg(if selected {
                cx.theme().list_active
            } else {
                cx.theme().group_box
            })
            .border_color(if selected { accent } else { cx.theme().border })
            .on_click(cx.listener({
                let focus = focus.clone();
                move |this, _, window: &mut Window, cx: &mut Context<Self>| {
                    focus.focus(window, cx);
                    this.selection = Some(Selection::Gate);
                    cx.notify();
                }
            }))
            .child(column)
    }

    fn detail_row(label: &str, value: &str) -> DescriptionItem {
        DescriptionItem::new(
            div()
                .child(label.to_string())
                .test_text(label.to_string())
                .into_any_element(),
        )
        .value(
            div()
                .child(value.to_string())
                .test_text(value.to_string())
                .into_any_element(),
        )
    }

    fn render_detail(&self, cx: &Context<Self>) -> impl IntoElement {
        let (title, rows): (String, Vec<(String, String)>) = match &self.selection {
            Some(Selection::Card(id)) => match self.view.cards.iter().find(|card| &card.id == id) {
                Some(card) => {
                    let mut rows = vec![
                        ("Agent".to_string(), card.id.clone()),
                        ("Lane".to_string(), card.lane.clone()),
                        (
                            "Model".to_string(),
                            card.model.clone().unwrap_or_else(|| "—".to_string()),
                        ),
                        ("State".to_string(), card.state.label().to_string()),
                        ("Task".to_string(), card.task.clone()),
                    ];
                    if !card.reason.is_empty() {
                        rows.push(("Reason".to_string(), card.reason.clone()));
                    }
                    if let Some(progress) = &card.progress {
                        rows.push(("Progress".to_string(), progress.label.clone()));
                    }
                    (card.id.clone(), rows)
                }
                None => ("Details".to_string(), Vec::new()),
            },
            Some(Selection::Panel(CommandPanel::Orchestrator)) => (
                panel_name(CommandPanel::Orchestrator).to_string(),
                vec![
                    ("Stage".to_string(), self.view.stage.label.clone()),
                    ("Objective".to_string(), self.view.objective.clone()),
                    ("Overall".to_string(), self.view.overall.label.clone()),
                    ("Summary".to_string(), self.view.summary_text.clone()),
                ],
            ),
            Some(Selection::Panel(kind)) => {
                let data = self.panel_data(*kind);
                let mut rows = vec![
                    ("Role".to_string(), data.role.to_string()),
                    ("State".to_string(), data.state_label.clone()),
                    ("Detail".to_string(), data.detail.clone()),
                ];
                if *kind == CommandPanel::Hermes {
                    rows.push((
                        "Assigned".to_string(),
                        self.view.hermes.assigned_count.to_string(),
                    ));
                    rows.push((
                        "Running".to_string(),
                        self.view.hermes.running_count.to_string(),
                    ));
                }
                (data.role.to_string(), rows)
            }
            Some(Selection::Gate) => {
                let mut rows = vec![
                    ("Gate".to_string(), "Review gate".to_string()),
                    ("State".to_string(), self.view.reviewer.state_label.clone()),
                    ("Detail".to_string(), self.view.reviewer.detail.clone()),
                ];
                if let Some(execution) = &self.view.execution {
                    let awaiting = execution.scope.awaiting_review
                        + execution.scope.awaiting_orchestrator
                        + execution.scope.awaiting_human;
                    rows.push(("Awaiting review".to_string(), awaiting.to_string()));
                }
                ("Review gate".to_string(), rows)
            }
            None => ("Details".to_string(), Vec::new()),
        };
        v_flex()
            .id("arch-detail")
            .test_support()
            .role(Role::Group)
            .aria_label(title.clone())
            .flex_shrink_0()
            .min_w_0()
            .min_h_0()
            .when(self.narrow, |panel| {
                panel.w_full().h(rems(18.)).border_t_1()
            })
            .when(!self.narrow, |panel| {
                panel.w(rems(22.)).h_full().border_l_1()
            })
            .border_color(cx.theme().border)
            .overflow_y_scroll()
            .child(
                v_flex()
                    .p_4()
                    .gap_4()
                    .child(
                        div()
                            .text_lg()
                            .font_semibold()
                            .child(title.clone())
                            .test_text(title),
                    )
                    .child(
                        DescriptionList::vertical().columns(1).children(
                            rows.iter()
                                .map(|(label, value)| Self::detail_row(label, value)),
                        ),
                    ),
            )
    }
}

impl Render for ArchitectureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_card = self
            .selection
            .as_ref()
            .and_then(|selection| match selection {
                Selection::Card(id) => Some(id.clone()),
                Selection::Panel(_) | Selection::Gate => None,
            });
        let has_selection = self.selection.is_some();
        let border = cx.theme().border;
        let result = border.opacity(0.6);
        let primary = cx.theme().primary;
        let success = cx.theme().success;
        let dimmed = border.opacity(0.25);
        let stroke = rems(0.09375).to_pixels(window.rem_size());
        let wide = rems(0.125).to_pixels(window.rem_size());
        // S3b: advance the packet model once per render, then keep the frame loop
        // alive only while packets are travelling (nothing animates when idle).
        let now = anim_ms();
        let frames = self.motion.frame(now);
        if self.motion.is_animating() && !cx.reduce_motion() {
            window.request_animation_frame();
        }
        // S4b: advance the fx model once per render and keep the frame loop alive
        // while any ripple, ring or flash is live, or while the ambient field is drifting.
        let working = self
            .view
            .cards
            .iter()
            .filter(|card| card.state == CardState::Running)
            .count() as u32;
        let connection = fx_connection(self.state.read(cx).status());
        let fx = self.fx.frame(now, working, connection);
        if !cx.reduce_motion()
            && (self.fx.is_animating(now) || !fx.frozen)
            && self.fx_tick.is_none()
        {
            self.fx_tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs_f64(arch_fx::FRAME_MS / 1000.0))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.fx_tick = None;
                    cx.notify();
                });
            }));
        }
        // Rounded orthogonal routes: Move -> move_to, Line -> line_to, Quad(ctrl, to) -> curve_to.
        let paints: Vec<(Rc<[RouteSeg]>, Hsla, Pixels)> = self
            .layout
            .edges
            .iter()
            .filter_map(|edge| {
                let segs = self
                    .routes
                    .get(&edge.key)
                    .map(|(route, _)| Rc::clone(route))?;
                let mine = selected_card.as_deref() == Some(edge.agent.as_str());
                // A static send keeps its edge highlighted in the primary tone
                // until its ack lands (`acks` edge key → end time).
                let acked = self.acks.get(&edge.key).is_some_and(|until| *until > now);
                let (color, width) = if mine {
                    (primary, wide)
                } else if acked {
                    (primary, stroke)
                } else if has_selection {
                    (dimmed, stroke)
                } else {
                    match edge.kind {
                        EdgeKind::Dispatch => (border, stroke),
                        EdgeKind::Result => (result, stroke),
                    }
                };
                Some((segs, color, width))
            })
            .collect();
        // Packet paint data (S3b): resolved here so the canvas paint closure owns
        // plain points and theme tokens instead of view borrows.
        let mut packets: Vec<PacketPaint> = Vec::new();
        let mut packet_labels: Vec<PacketLabel> = Vec::new();
        for frame in &frames {
            if frame.phase != arch_motion::PacketPhase::Travel {
                continue;
            }
            let Some(edge) = self
                .layout
                .edges
                .iter()
                .find(|edge| edge.key == frame.edge_key)
            else {
                continue;
            };
            let Some((route, len)) = self.routes.get(&frame.edge_key) else {
                continue;
            };
            let (head_color, trail_color) = match edge.kind {
                EdgeKind::Dispatch => (primary, border),
                EdgeKind::Result => (success, result),
            };
            let point =
                |q: f32| arch_motion::point_at_len(route.as_ref(), *len, q).unwrap_or_default();
            let head = point(frame.head);
            packets.push(PacketPaint {
                head,
                trail: point(frame.trail),
                ghosts: frame.ghosts.iter().map(|ghost| point(*ghost)).collect(),
                head_color,
                trail_color,
                opacity: frame.opacity,
            });
            // The label rides beside the head only while travelling, as a real
            // element — never painted onto the canvas.
            if !frame.label.is_empty() {
                packet_labels.push(PacketLabel {
                    x: head.0,
                    y: head.1,
                    label: frame.label.clone(),
                    opacity: frame.opacity,
                });
            }
        }
        // Fx paint data (S4b): resolved here so the canvas paint closure owns
        // plain points and theme tokens instead of view borrows. Ripples and the
        // ambient field are motion: skipped under reduced motion, like the packets.
        let strength = if fx.frozen { 0.45 } else { 1.0 };
        let particle_color = |particle: &arch_fx::Particle| {
            if fx.frozen {
                cx.theme().muted_foreground
            } else if particle.primary {
                cx.theme().cyan
            } else {
                cx.theme().primary
            }
        };
        let (field_links, field_particles, scan): (
            Vec<FieldLinkPaint>,
            Vec<FieldParticlePaint>,
            Option<ScanPaint>,
        ) = if cx.reduce_motion() {
            (Vec::new(), Vec::new(), None)
        } else {
            let links = fx
                .links
                .iter()
                .filter_map(|(i, j, alpha)| {
                    let a = fx.particles.get(*i)?;
                    let b = fx.particles.get(*j)?;
                    Some(FieldLinkPaint {
                        a: (a.x, a.y),
                        b: (b.x, b.y),
                        color: particle_color(a),
                        alpha: *alpha,
                    })
                })
                .collect();
            let particles = fx
                .particles
                .iter()
                .map(|particle| FieldParticlePaint {
                    center: (particle.x, particle.y),
                    radius: particle.r,
                    color: particle_color(particle),
                })
                .collect();
            let scan = fx.scan_y.map(|y| ScanPaint {
                y,
                width: self.layout.width,
                color: cx.theme().cyan,
                strength,
            });
            (links, particles, scan)
        };
        let ripples: Vec<RipplePaint> = if cx.reduce_motion() {
            Vec::new()
        } else {
            fx.ripples
                .iter()
                .map(|(ripple, k, eased)| RipplePaint {
                    center: ripple.center,
                    reach: ripple.reach,
                    k: *k,
                    eased: *eased,
                    color: fx_tone_color(ripple.tone, cx.theme()),
                })
                .collect()
        };
        let rings: Vec<RingPaint> = fx
            .shifting
            .iter()
            .filter_map(|(id, tone)| {
                let (_, rect) = self.layout.cards.iter().find(|(card, _)| card == id)?;
                // Pad the ring outward so the 2 px stroke clears the card surface.
                Some(RingPaint {
                    rect: arch_layout::Rect {
                        x: rect.x - 2.0,
                        y: rect.y - 2.0,
                        w: rect.w + 4.0,
                        h: rect.h + 4.0,
                    },
                    color: fx_tone_color(*tone, cx.theme()),
                })
            })
            .collect();
        let flashing: HashSet<String> = fx.flashing.iter().cloned().collect();
        let map = div()
            .relative()
            .flex_shrink_0()
            .w(Pixels::from(self.layout.width))
            .h(Pixels::from(self.layout.height))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, _| {
                        let at = |x: f32, y: f32| {
                            bounds.origin + point(Pixels::from(x), Pixels::from(y))
                        };
                        if let Some(scan) = &scan {
                            let band = Bounds::new(
                                at(0.0, scan.y - 90.0),
                                size(Pixels::from(scan.width), Pixels::from(96.0)),
                            );
                            window.paint_quad(fill(
                                band,
                                linear_gradient(
                                    180.,
                                    linear_color_stop(transparent_black(), 0.),
                                    linear_color_stop(scan.color.opacity(0.05 * scan.strength), 1.),
                                ),
                            ));
                        }
                        for link in &field_links {
                            let mut path = PathBuilder::stroke(Pixels::from(1.0));
                            path.move_to(at(link.a.0, link.a.1));
                            path.line_to(at(link.b.0, link.b.1));
                            if let Ok(path) = path.build() {
                                window.paint_path(path, link.color.opacity(link.alpha * strength));
                            }
                        }
                        for particle in &field_particles {
                            window.paint_quad(circle(
                                at(particle.center.0, particle.center.1),
                                Pixels::from(particle.radius),
                                particle.color.opacity(0.5 * strength),
                            ));
                        }
                        for (segs, color, width) in &paints {
                            let mut path = PathBuilder::stroke(*width);
                            for seg in segs.iter() {
                                match seg {
                                    RouteSeg::Move(x, y) => path.move_to(at(*x, *y)),
                                    RouteSeg::Line(x, y) => path.line_to(at(*x, *y)),
                                    RouteSeg::Quad(ctrl, to) => {
                                        path.curve_to(at(to.0, to.1), at(ctrl.0, ctrl.1));
                                    }
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, *color);
                            }
                        }
                        // S3b packets ride above the routes: a short trail stroke,
                        // fading ghosts behind the head, then the head dot — all
                        // faded by the frame opacity.
                        for packet in &packets {
                            let mut trail = PathBuilder::stroke(Pixels::from(2.0));
                            trail.move_to(at(packet.trail.0, packet.trail.1));
                            trail.line_to(at(packet.head.0, packet.head.1));
                            if let Ok(path) = trail.build() {
                                window.paint_path(path, packet.trail_color.opacity(packet.opacity));
                            }
                            for (i, ghost) in packet.ghosts.iter().enumerate() {
                                let radius = (2.5 - 0.375 * i as f32).max(1.0);
                                let alpha = packet.opacity * (0.5 - 0.1 * i as f32).max(0.06);
                                window.paint_quad(circle(
                                    at(ghost.0, ghost.1),
                                    Pixels::from(radius),
                                    packet.head_color.opacity(alpha),
                                ));
                            }
                            window.paint_quad(circle(
                                at(packet.head.0, packet.head.1),
                                Pixels::from(4.0),
                                packet.head_color.opacity(packet.opacity),
                            ));
                        }
                        // S4b fx: shift rings ride above the routes but under the
                        // cards (the ring is padded outward, so it stays visible),
                        // then the ripples as 2 px stroked circles built from 32
                        // line segments, fading with their progress.
                        for ring in &rings {
                            let rect = ring.rect;
                            let mut path = PathBuilder::stroke(Pixels::from(2.0));
                            path.move_to(at(rect.x, rect.y));
                            path.line_to(at(rect.right(), rect.y));
                            path.line_to(at(rect.right(), rect.bottom()));
                            path.line_to(at(rect.x, rect.bottom()));
                            path.close();
                            if let Ok(path) = path.build() {
                                window.paint_path(path, ring.color);
                            }
                        }
                        const RIPPLE_SEGMENTS: usize = 32;
                        for ripple in &ripples {
                            let center = at(ripple.center.0, ripple.center.1);
                            for ring in 0..2 {
                                let kk = (ripple.eased - ring as f32 * 0.18).max(0.0);
                                if kk == 0.0 {
                                    continue;
                                }
                                let radius = 14.0 + ripple.reach * kk;
                                let opacity =
                                    (1.0 - ripple.k) * if ring == 0 { 0.36 } else { 0.14 };
                                let width = if ring == 0 { 1.6 } else { 1.0 };
                                let mut path = PathBuilder::stroke(Pixels::from(width));
                                for i in 0..=RIPPLE_SEGMENTS {
                                    let angle =
                                        i as f32 / RIPPLE_SEGMENTS as f32 * std::f32::consts::TAU;
                                    let point = point(
                                        center.x + Pixels::from(radius * angle.cos()),
                                        center.y + Pixels::from(radius * angle.sin()),
                                    );
                                    if i == 0 {
                                        path.move_to(point);
                                    } else {
                                        path.line_to(point);
                                    }
                                }
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, ripple.color.opacity(opacity));
                                }
                            }
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(self.layout.panels.iter().map(|(kind, rect)| {
                self.render_panel(*kind, cx)
                    .absolute()
                    .left(Pixels::from(rect.x))
                    .top(Pixels::from(rect.y))
                    .w(Pixels::from(rect.w))
                    .h(Pixels::from(rect.h))
            }))
            .children(self.layout.cards.iter().filter_map(|(id, rect)| {
                let card = self.view.cards.iter().find(|card| &card.id == id)?;
                Some(
                    self.render_card(card, &flashing, cx)
                        .absolute()
                        .left(Pixels::from(rect.x))
                        .top(Pixels::from(rect.y))
                        .w(Pixels::from(rect.w))
                        .h(Pixels::from(rect.h)),
                )
            }))
            .child({
                let gate = self.layout.gate;
                self.render_gate(cx)
                    .absolute()
                    .left(Pixels::from(gate.x))
                    .top(Pixels::from(gate.y))
                    .w(Pixels::from(gate.w))
                    .h(Pixels::from(gate.h))
            })
            .children(self.layout.labels.into_iter().flat_map(
                |((assignment_x, assignment_y), (result_x, result_y))| {
                    [
                        div()
                            .absolute()
                            .left(Pixels::from(assignment_x))
                            .top(Pixels::from(assignment_y))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("assignment · Hermes")
                            .test_text("assignment · Hermes"),
                        div()
                            .absolute()
                            .left(Pixels::from(result_x))
                            .top(Pixels::from(result_y))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("result · review")
                            .test_text("result · review"),
                    ]
                },
            ))
            .children(packet_labels.iter().map(|packet| {
                div()
                    .absolute()
                    .left(Pixels::from(packet.x + 9.0))
                    .top(Pixels::from(packet.y - 9.0))
                    .text_xs()
                    .font_medium()
                    .opacity(packet.opacity)
                    .text_color(cx.theme().muted_foreground)
                    .child(packet.label.clone())
                    .test_text(packet.label.clone())
            }));
        let world = div()
            .id("arch-canvas")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_x_scroll()
            .overflow_y_scroll()
            .on_prepaint({
                let view = cx.entity().downgrade();
                move |bounds, window, cx| {
                    let width = f32::from(bounds.size.width);
                    if view
                        .read_with(cx, |this, _| (this.canvas_width - width).abs() > 0.5)
                        .unwrap_or(false)
                    {
                        window.defer(cx, move |_, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.canvas_width = width;
                                this.rebuild(cx);
                            });
                        });
                    }
                }
            })
            .child(map);
        let offline = self.state.read(cx).status() == ConnectionStatus::Offline;
        let stage_tone = tone_color(self.view.stage.tone, cx.theme());
        let overall_tone = tone_color(self.view.overall.tone, cx.theme());
        let has_selection = self.selection.is_some();
        let empty_cards = self.view.cards.is_empty();
        v_flex()
            .id("view-architecture")
            .test_support()
            .size_full()
            .min_w_0()
            .min_h_0()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && this.selection.take().is_some() {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .on_prepaint({
                let view = cx.entity().downgrade();
                move |bounds, window, cx| {
                    let narrow = bounds.size.width < rems(50.).to_pixels(window.rem_size());
                    if view
                        .read_with(cx, |this, _| this.narrow != narrow)
                        .unwrap_or(false)
                    {
                        window.defer(cx, move |_, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.narrow = narrow;
                                cx.notify();
                            });
                        });
                    }
                }
            })
            .child(
                v_flex()
                    .p_4()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .child("Architecture")
                            .test_text("Architecture"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.view.subtitle.clone())
                            .test_text(self.view.subtitle.clone()),
                    )
                    .when(offline, |header| {
                        header.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Offline · Showing last available data")
                                .test_text("Offline · Showing last available data"),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .child(
                                div()
                                    .font_medium()
                                    .text_color(stage_tone)
                                    .child(self.view.stage.label.clone())
                                    .test_text(self.view.stage.label.clone()),
                            )
                            .child(div().text_color(cx.theme().muted_foreground).child("·"))
                            .child(
                                div()
                                    .font_medium()
                                    .text_color(overall_tone)
                                    .child(self.view.overall.label.clone())
                                    .test_text(self.view.overall.label.clone()),
                            ),
                    )
                    .child(
                        Select::new(&self.project)
                            .id("arch-project")
                            .accessibility_label("Project")
                            .placeholder("—")
                            .disabled(self.project_name.is_none())
                            .w_full(),
                    )
                    .when(empty_cards && self.project_name.is_some(), |header| {
                        header.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("No agents assigned in this project.")
                                .test_text("No agents assigned in this project."),
                        )
                    }),
            )
            .child(if self.project_name.is_none() {
                if self.state.read(cx).is_loading() {
                    v_flex()
                        .id("architecture-loading")
                        .test_support()
                        .role(Role::Status)
                        .aria_label("Loading architecture")
                        .size_full()
                        .p_4()
                        .gap_3()
                        .child(Skeleton::new())
                        .child(Skeleton::new().secondary())
                        .child(Skeleton::new().secondary())
                        .into_any_element()
                } else {
                    div()
                        .p_4()
                        .text_color(cx.theme().muted_foreground)
                        .child("No projects yet.")
                        .test_text("No projects yet.")
                        .into_any_element()
                }
            } else {
                div()
                    .flex()
                    .items_stretch()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .when(self.narrow, |body| body.flex_col())
                    .child(world)
                    .when(has_selection, |body| body.child(self.render_detail(cx)))
                    .into_any_element()
            })
    }
}
