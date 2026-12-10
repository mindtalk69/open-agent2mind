//! Read-only project topology and node inspector (oa2m-arch A1+A2).

use std::collections::BTreeMap;

use gpui_kit::base::{ElementExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Selectable, StyledExt,
    button::Button,
    description_list::{DescriptionItem, DescriptionList},
    select::{Select, SelectEvent, SelectState},
    skeleton::Skeleton,
    v_flex,
};
use gpui_kit::{prelude::*, *};

#[cfg(not(test))]
use crate::architecture as graph;
use crate::state::{AppState, ConnectionStatus, StateEvent};
#[cfg(not(test))]
use crate::theme::AppThemeExt;

// Shell integration tests include views/mod.rs without the root model module.
#[cfg(test)]
#[path = "../architecture.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root graph module."
)]
mod graph;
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

pub(crate) use graph::{ArchEdge, Placed};
use graph::{ArchGraph, ArchNode, ArchTone, NODE_W, layout};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EdgeEmphasis {
    Normal,
    Highlighted,
    Dimmed,
}

/// Attach to the facing vertical boundaries, preserving edge direction.
/// On the same row, use the source bottom and target top.
pub(crate) fn edge_points(from: &Placed, to: &Placed) -> ((f32, f32), (f32, f32)) {
    let (from_y, to_y) = if from.y <= to.y {
        (from.y + from.h, to.y)
    } else {
        (from.y, to.y + to.h)
    };
    ((from.x + from.w / 2., from_y), (to.x + to.w / 2., to_y))
}

pub(crate) fn edge_emphasis(edge: &ArchEdge, selected: Option<&str>) -> EdgeEmphasis {
    match selected {
        None => EdgeEmphasis::Normal,
        Some(id) if id == edge.from || id == edge.to => EdgeEmphasis::Highlighted,
        Some(_) => EdgeEmphasis::Dimmed,
    }
}

pub struct ArchitectureView {
    state: Entity<AppState>,
    project: Entity<SelectState<Vec<SharedString>>>,
    project_name: Option<SharedString>,
    graph: ArchGraph,
    selected_id: Option<String>,
    node_focus: BTreeMap<String, FocusHandle>,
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
            graph: ArchGraph::default(),
            selected_id: None,
            node_focus: BTreeMap::new(),
            canvas_width: NODE_W,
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

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        // AppState retains only undismissed notices, but drops their raw agent/project
        // metadata. An explicit fleet target is attributable; prose is not.
        let notices: Vec<_> = state
            .notices()
            .iter()
            .filter_map(|notice| {
                let agent = notice.action.as_ref()?.target.strip_prefix("fleet/")?;
                Some(a2m_api::Notice {
                    id: notice.id.clone(),
                    at: String::new(),
                    kind: None,
                    severity: None,
                    title: Some(notice.title.clone()),
                    agent: Some(agent.to_owned()),
                    project: None,
                    dismissed: false,
                    extra: Default::default(),
                })
            })
            .collect();
        self.graph = self
            .project_name
            .as_ref()
            .and_then(|name| {
                state
                    .projects()
                    .iter()
                    .find(|project| project.name == name.as_ref())
            })
            .map(|project| graph::build_graph(project, state.fleet(), state.providers(), &notices))
            .unwrap_or_default();
        self.selected_id = self
            .selected_id
            .take()
            .filter(|id| self.graph.nodes.iter().any(|node| &node.id == id));
        self.node_focus
            .retain(|id, _| self.graph.nodes.iter().any(|node| &node.id == id));
        for node in &self.graph.nodes {
            self.node_focus
                .entry(node.id.clone())
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
        cx.notify();
    }

    fn render_node(&self, node: &ArchNode, cx: &Context<Self>) -> Button {
        let selected = self.selected_id.as_deref() == Some(&node.id);
        let tone = match node.tone {
            ArchTone::Idle => cx.theme().muted_foreground,
            ArchTone::Running => cx.theme().primary,
            ArchTone::Ok => cx.theme().success,
            ArchTone::Failed => cx.theme().danger,
        };
        let id = node.id.clone();
        let focus = self.node_focus[&node.id].clone();
        Button::new(SharedString::from(format!("arch-node-{}", node.id)))
            .track_focus(&focus)
            .accessibility_label(format!(
                "{} · {}",
                node.label,
                node.sub.as_deref().unwrap_or("—")
            ))
            .selected(selected)
            .rounded(cx.radius_sm())
            .bg(if selected {
                cx.theme().list_active
            } else {
                cx.theme().group_box
            })
            .border_color(if node.ring {
                cx.theme().danger
            } else if selected {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                focus.focus(window, cx);
                this.selected_id = Some(id.clone());
                cx.notify();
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
                            .text_color(tone)
                            .child(node.label.clone())
                            .test_text(node.label.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(node.sub.clone().unwrap_or_else(|| "—".into())),
                    ),
            )
    }

    fn render_detail(&self, node: &ArchNode, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .id("arch-detail")
            .test_support()
            .role(Role::Group)
            .aria_label(node.label.clone())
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
                            .child(node.label.clone())
                            .test_text(node.label.clone()),
                    )
                    .child(DescriptionList::vertical().columns(1).children(
                        node.detail.iter().map(|(label, value)| {
                            let value = value.clone().unwrap_or_else(|| "—".into());
                            DescriptionItem::new(
                                div()
                                    .child(label.clone())
                                    .test_text(label.clone())
                                    .into_any_element(),
                            )
                            .value(
                                div()
                                    .child(value.clone())
                                    .test_text(value)
                                    .into_any_element(),
                            )
                        }),
                    )),
            )
    }
}

impl Render for ArchitectureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let placed = layout(&self.graph, self.canvas_width);
        // Layout owns fixed pixel geometry; the view only converts its coordinates
        // to GPUI's typed units. Interface spacing remains theme/rem based.
        let edges: Vec<_> = self
            .graph
            .edges
            .iter()
            .filter_map(|edge| {
                let from = placed.placed.iter().find(|node| node.id == edge.from)?;
                let to = placed.placed.iter().find(|node| node.id == edge.to)?;
                let (from, to) = edge_points(from, to);
                Some((
                    point(Pixels::from(from.0), Pixels::from(from.1)),
                    point(Pixels::from(to.0), Pixels::from(to.1)),
                    edge_emphasis(edge, self.selected_id.as_deref()),
                ))
            })
            .collect();
        let color = cx.theme().border;
        let highlighted_color = cx.theme().primary;
        let dimmed_color = color.opacity(0.25);
        let stroke = rems(0.09375).to_pixels(window.rem_size());
        let highlighted_stroke = rems(0.125).to_pixels(window.rem_size());
        let canvas = div()
            .relative()
            .flex_shrink_0()
            .w(Pixels::from(placed.width))
            .h(Pixels::from(placed.height))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, _| {
                        for (from, to, emphasis) in &edges {
                            let (color, stroke) = match emphasis {
                                EdgeEmphasis::Normal => (color, stroke),
                                EdgeEmphasis::Highlighted => {
                                    (highlighted_color, highlighted_stroke)
                                }
                                EdgeEmphasis::Dimmed => (dimmed_color, stroke),
                            };
                            let mut path = PathBuilder::stroke(stroke);
                            path.move_to(bounds.origin + *from);
                            path.line_to(bounds.origin + *to);
                            if let Ok(path) = path.build() {
                                window.paint_path(path, color);
                            }
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(
                self.graph
                    .nodes
                    .iter()
                    .zip(&placed.placed)
                    .map(|(node, position)| {
                        self.render_node(node, cx)
                            .absolute()
                            .left(Pixels::from(position.x))
                            .top(Pixels::from(position.y))
                            .w(Pixels::from(position.w))
                            .h(Pixels::from(position.h))
                    }),
            );
        let graph = div()
            .id("arch-canvas")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .on_prepaint({
                let view = cx.entity().downgrade();
                move |bounds, window, cx| {
                    let width = f32::from(bounds.size.width).max(NODE_W);
                    if view
                        .read_with(cx, |this, _| (this.canvas_width - width).abs() > 0.5)
                        .unwrap_or(false)
                    {
                        window.defer(cx, move |_, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.canvas_width = width;
                                cx.notify();
                            });
                        });
                    }
                }
            })
            .child(canvas);
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| self.graph.nodes.iter().find(|node| &node.id == id));
        let offline = self.state.read(cx).status() == ConnectionStatus::Offline;
        v_flex()
            .id("view-architecture")
            .test_support()
            .size_full()
            .min_w_0()
            .min_h_0()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && this.selected_id.take().is_some() {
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
                        Select::new(&self.project)
                            .id("arch-project")
                            .accessibility_label("Project")
                            .placeholder("—")
                            .disabled(self.project_name.is_none())
                            .w_full(),
                    ),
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
                    .child(graph)
                    .when_some(selected, |body, node| {
                        body.child(self.render_detail(node, cx))
                    })
                    .into_any_element()
            })
    }
}
