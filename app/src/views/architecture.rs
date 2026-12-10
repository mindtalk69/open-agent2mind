//! Architecture command map (oa2m-arch S2b): command panels, agent cards and the
//! review gate laid out by `arch_layout::layout_map` from `arch_model::derive`.
//!
//! Domain logic stays in `arch_model`/`arch_layout`; the view only maps data to elements.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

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
use crate::arch_layout;
#[cfg(not(test))]
use crate::arch_model;
use crate::state::{AppState, ConnectionStatus, StateEvent};
#[cfg(not(test))]
use crate::theme::AppThemeExt;

// Shell integration tests include views/mod.rs without the root model modules.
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
use arch_model::{AgentCard, ArchInput, RoleCard, RouteSeg};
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

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// One command panel's rendered fields: role name, state label, detail, accent tone.
struct PanelData {
    role: &'static str,
    state_label: String,
    tone: Tone,
    detail: String,
}

pub struct ArchitectureView {
    state: Entity<AppState>,
    project: Entity<SelectState<Vec<SharedString>>>,
    project_name: Option<SharedString>,
    view: arch_model::ArchView,
    layout: arch_layout::MapLayout,
    selection: Option<Selection>,
    focus: BTreeMap<String, FocusHandle>,
    canvas_width: f32,
    narrow: bool,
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
            selection: None,
            focus: BTreeMap::new(),
            canvas_width: 1200.,
            narrow: true,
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

    fn render_card(&self, card: &AgentCard, cx: &Context<Self>) -> Button {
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
        for value in [
            card.lane.clone(),
            model,
            card.state.label().to_string(),
            card.task.clone(),
        ] {
            column = column.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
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
        let dimmed = border.opacity(0.25);
        let stroke = rems(0.09375).to_pixels(window.rem_size());
        let wide = rems(0.125).to_pixels(window.rem_size());
        // Rounded orthogonal routes: Move -> move_to, Line -> line_to, Quad(ctrl, to) -> curve_to.
        let paints: Vec<(Vec<RouteSeg>, Hsla, Pixels)> = self
            .layout
            .edges
            .iter()
            .map(|edge| {
                let segs = arch_model::route_path(&edge.points, ROUTE_RADIUS);
                let mine = selected_card.as_deref() == Some(edge.agent.as_str());
                let (color, width) = if mine {
                    (primary, wide)
                } else if has_selection {
                    (dimmed, stroke)
                } else {
                    match edge.kind {
                        EdgeKind::Dispatch => (border, stroke),
                        EdgeKind::Result => (result, stroke),
                    }
                };
                (segs, color, width)
            })
            .collect();
        let map = div()
            .relative()
            .flex_shrink_0()
            .w(Pixels::from(self.layout.width))
            .h(Pixels::from(self.layout.height))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, _| {
                        for (segs, color, width) in &paints {
                            let mut path = PathBuilder::stroke(*width);
                            let at = |x: f32, y: f32| {
                                bounds.origin + point(Pixels::from(x), Pixels::from(y))
                            };
                            for seg in segs {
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
                    self.render_card(card, cx)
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
            ));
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
