//! Read-only fleet activity and notices for the operator.

use crate::state::{
    AppState, ConnectionStatus, Dispatch, DispatchResult, NoticeSeverity, StateEvent,
};
#[cfg(not(test))]
use crate::theme::AppThemeExt;
use gpui_kit::assets::IconName;
use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Icon, Sizable,
    empty::{Empty, EmptyHeader, EmptyTitle},
    h_flex,
    scroll::ScrollableElement,
    skeleton::Skeleton,
    tab::{Tab, TabBar},
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

// Existing integration tests include views/mod.rs without the root theme module.
#[cfg(test)]
#[path = "../theme.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone view test crates do not all declare crate::theme; keep the token source shared."
)]
mod theme;
#[cfg(test)]
use theme::AppThemeExt;

fn value_or_dash(value: &str) -> &str {
    if value.is_empty() { "—" } else { value }
}

fn dispatch_label(result: &DispatchResult) -> &'static str {
    match result {
        DispatchResult::Running => "Running",
        DispatchResult::Merged => "Merged",
        DispatchResult::Review => "Review",
        DispatchResult::Held => "Held",
        DispatchResult::Failed => "Failed",
        DispatchResult::Queued => "Queued",
    }
}

fn dispatch_color(result: &DispatchResult, cx: &App) -> Hsla {
    match result {
        DispatchResult::Running => cx.live(),
        DispatchResult::Merged => cx.theme().success,
        DispatchResult::Review => cx.theme().info,
        DispatchResult::Held => cx.theme().warning,
        DispatchResult::Failed => cx.theme().danger,
        DispatchResult::Queued => cx.theme().muted_foreground,
    }
}

fn empty(title: &'static str) -> Empty {
    Empty::new().header(EmptyHeader::new().title(EmptyTitle::new().child(title.test_text(title))))
}

fn panel(id: &'static str, cx: &App) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    v_flex()
        .id(id)
        .test_support()
        .w_full()
        .min_w_0()
        .p_4()
        .gap_3()
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
}

struct RecentTable {
    rows: Vec<Dispatch>,
    columns: Vec<Column>,
}

impl RecentTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let dispatch = &self.rows[row];
        match col {
            0 => value_or_dash(&dispatch.at),
            1 => value_or_dash(&dispatch.agent),
            2 => value_or_dash(&dispatch.lane),
            3 => value_or_dash(&dispatch.work),
            _ => dispatch_label(&dispatch.result),
        }
        .into()
    }
}

impl TableDelegate for RecentTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }
    fn column(&self, col: usize, _: &App) -> Column {
        self.columns[col].clone()
    }
    fn render_th(
        &mut self,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        // Keep the short visible heading; its accessible name distinguishes global Work navigation.
        let label = if self.columns[col].key == "work" {
            SharedString::from("Work")
        } else {
            self.columns[col].name.clone()
        };
        div().child(label.clone().test_text(label))
    }
    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let dispatch = &self.rows[row];
        div().id(SharedString::from(format!(
            "dispatch-{}-{}",
            dispatch.at, dispatch.agent
        )))
    }
    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col).into())
    }
    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .when(col == 4, |cell| {
                cell.text_color(dispatch_color(&self.rows[row].result, cx))
            })
            .child(self.cell_text(row, col))
    }
}

pub struct DashboardView {
    state: Entity<AppState>,
    recent: Entity<TableState<RecentTable>>,
    selected_id: Option<SharedString>,
    _subscription: Subscription,
}

impl DashboardView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(test)]
        if !cx.has_global::<theme::LiveColor>() {
            theme::apply(cx);
        }
        let recent = cx.new(|cx| {
            TableState::new(
                RecentTable {
                    rows: state.read(cx).recent_dispatches().to_vec(),
                    columns: [
                        ("time", "Time", 15.),
                        ("agent", "Agent", 8.),
                        ("lane", "Lane", 7.),
                        ("work", "Dispatch work", 22.),
                        ("result", "Result", 7.),
                    ]
                    .map(|(id, label, width)| {
                        Column::new(id, label).width(rems(width).to_pixels(window.rem_size()))
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(false)
        });
        let subscription = cx.subscribe(state, |this, state, _: &StateEvent, cx| {
            let rows = state.read(cx).recent_dispatches().to_vec();
            this.recent.update(cx, |table, cx| {
                table.delegate_mut().rows = rows;
                table.refresh(cx);
                cx.notify();
            });
            cx.notify();
        });
        Self {
            state: state.clone(),
            recent,
            selected_id: Some("timeline".into()),
            _subscription: subscription,
        }
    }

    fn render_summary(&self, cx: &App) -> impl IntoElement {
        let summary = self.state.read(cx).summary();
        h_flex()
            .id("dashboard-summary")
            .test_support()
            .items_stretch()
            .flex_wrap()
            .gap_4()
            .p_4()
            .bg(cx.theme().group_box)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .children(
                [
                    ("running", "Running", Some(summary.running)),
                    ("queued", "Queued", Some(summary.queued)),
                    ("merged", "Merged today", summary.merged_today),
                    ("held", "Held at gate", Some(summary.held)),
                    ("reassigned", "Reassigned", summary.reassigned),
                ]
                .map(|(id, label, number)| {
                    let display = number.map_or_else(|| "—".to_owned(), |n| n.to_string());
                    let color = match (id, number.unwrap_or_default() > 0) {
                        ("running", true) => cx.live(),
                        ("held", true) => cx.theme().warning,
                        _ => cx.theme().foreground,
                    };
                    v_flex()
                        .id(SharedString::from(format!("dashboard-summary-{id}")))
                        .test_support()
                        .role(Role::Group)
                        .aria_label(format!("{label}: {display}"))
                        .flex_1()
                        .min_w(rems(7.))
                        .gap_1()
                        .child(
                            div()
                                .text_size(cx.theme().typography_tokens().xl.size)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color)
                                .child(display.clone().test_text(display)),
                        )
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(label.test_text(label)),
                        )
                }),
            )
    }

    fn render_timeline(&self, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        let mut timeline = v_flex()
            .id("dashboard-timeline")
            .test_support()
            .role(Role::Table)
            .aria_label("Fleet timeline in dispatch list order")
            .gap_1();
        if state.fleet().is_empty() {
            if state.is_loading() {
                return timeline
                    .child(
                        v_flex()
                            .id("dashboard-loading")
                            .test_support()
                            .role(Role::Status)
                            .aria_label("Loading dashboard")
                            .gap_3()
                            .child(Skeleton::new())
                            .child(Skeleton::new().secondary())
                            .child(Skeleton::new().secondary()),
                    )
                    .into_any_element();
            }
            return timeline.child(empty("No agents")).into_any_element();
        }
        timeline = timeline.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Dispatch list order".test_text("Dispatch list order")),
        );
        for agent in state.fleet() {
            let has_dispatch = state
                .recent_dispatches()
                .iter()
                .any(|dispatch| dispatch.agent == agent.agent);
            // Every lane shares the same slots, in the selector's order, without clock or duration claims.
            let bars =
                h_flex()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .children(state.recent_dispatches().iter().map(|dispatch| {
                        let slot = div().flex_1().min_w_0();
                        if dispatch.agent != agent.agent {
                            return slot.into_any_element();
                        }
                        let label = dispatch_label(&dispatch.result);
                        let color = dispatch_color(&dispatch.result, cx);
                        slot.child(
                            div()
                                .id(SharedString::from(format!(
                                    "timeline-dispatch-{}-{}",
                                    dispatch.at, dispatch.agent
                                )))
                                .test_support()
                                .role(Role::Group)
                                .aria_label(format!("{}: {label}", value_or_dash(&dispatch.work)))
                                .bg(cx.theme().muted)
                                .border_1()
                                .border_color(color)
                                .rounded(cx.radius_sm())
                                .px_2()
                                .py_1()
                                .text_sm()
                                .text_color(color)
                                .child(label.test_text(label)),
                        )
                        .into_any_element()
                    }));
            timeline = timeline.child(
                h_flex()
                    .id(SharedString::from(format!("timeline-{}", agent.agent)))
                    .test_support()
                    .role(Role::Row)
                    .aria_label(agent.agent.clone())
                    .min_h(rems(2.))
                    .gap_3()
                    .child(
                        div().w(rems(7.)).flex_shrink_0().child(
                            value_or_dash(&agent.agent)
                                .to_owned()
                                .test_text(value_or_dash(&agent.agent).to_owned()),
                        ),
                    )
                    .when(has_dispatch, |row| row.child(bars))
                    .when(!has_dispatch, |row| {
                        row.child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child("—".test_text("—")),
                        )
                    }),
            );
        }
        timeline.into_any_element()
    }

    fn render_pulse(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let map_selected = self.selected_id.as_deref() == Some("map");
        panel("dashboard-pulse", cx)
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Fleet pulse".test_text("Fleet pulse")),
                    )
                    .child(
                        TabBar::new("dashboard-pulse-tabs")
                            .segmented()
                            .small()
                            .selected_index(usize::from(map_selected))
                            .child(Tab::new().label("Timeline"))
                            .child(Tab::new().label("Map"))
                            .on_click(cx.listener(|this, ix, _, cx| {
                                this.selected_id =
                                    Some(if *ix == 1 { "map" } else { "timeline" }.into());
                                cx.notify();
                            })),
                    ),
            )
            .child(if map_selected {
                empty("Map comes in a later version").into_any_element()
            } else {
                self.render_timeline(cx)
            })
    }

    fn render_attention(&self, cx: &App) -> impl IntoElement {
        let state = self.state.read(cx);
        v_flex()
            .id("dashboard-attention")
            .test_support()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Needs attention".test_text("Needs attention")),
            )
            .when(state.notices().is_empty(), |section| {
                section.child(empty("No notices"))
            })
            .children(state.notices().iter().map(|notice| {
                let (severity, icon, color) = match notice.severity {
                    NoticeSeverity::Info => ("Info", IconName::Info, cx.theme().info),
                    NoticeSeverity::Warning => {
                        ("Warning", IconName::TriangleAlert, cx.theme().warning)
                    }
                    NoticeSeverity::Danger => ("Danger", IconName::CircleAlert, cx.theme().danger),
                };
                v_flex()
                    .id(SharedString::from(format!("notice-{}", notice.id)))
                    .test_support()
                    .role(Role::Article)
                    .aria_label(notice.title.clone())
                    .p_3()
                    .gap_2()
                    .bg(cx.theme().group_box)
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_color(color)
                            .child(Icon::new(icon).small())
                            .child(severity.test_text(severity)),
                    )
                    .child(
                        div().font_weight(FontWeight::MEDIUM).child(
                            value_or_dash(&notice.title)
                                .to_owned()
                                .test_text(value_or_dash(&notice.title).to_owned()),
                        ),
                    )
                    .child(
                        div().text_color(cx.theme().muted_foreground).child(
                            value_or_dash(&notice.body)
                                .to_owned()
                                .test_text(value_or_dash(&notice.body).to_owned()),
                        ),
                    )
                    .when_some(notice.action.as_ref(), |card, action| {
                        card.child(
                            div().text_sm().child(
                                value_or_dash(&action.label)
                                    .to_owned()
                                    .test_text(value_or_dash(&action.label).to_owned()),
                            ),
                        )
                    })
            }))
    }
}

impl Render for DashboardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let subtitle = format!(
            "{} agents on {}",
            state.fleet().len(),
            value_or_dash(state.server_label())
        );
        let offline = state.status() == ConnectionStatus::Offline;
        let has_recent = !state.recent_dispatches().is_empty();
        v_flex()
            .id("view-dashboard")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .size_full()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .p_4()
                            .gap_4()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(cx.theme().typography_tokens().xl.size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Dashboard".test_text("Dashboard")),
                                    )
                                    .child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(subtitle.clone().test_text(subtitle)),
                                    )
                                    .when(offline, |header| {
                                        header.child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(
                                                    "Offline · Showing last available data"
                                                        .test_text(
                                                            "Offline · Showing last available data",
                                                        ),
                                                ),
                                        )
                                    }),
                            )
                            .child(self.render_summary(cx))
                            .child(self.render_pulse(cx))
                            .child(self.render_attention(cx))
                            .child(
                                panel("dashboard-recent", cx)
                                    .child(
                                        div().font_weight(FontWeight::SEMIBOLD).child(
                                            "Recent dispatches".test_text("Recent dispatches"),
                                        ),
                                    )
                                    .child(if has_recent {
                                        div()
                                            .h(rems(16.))
                                            .min_w_0()
                                            .child(
                                                DataTable::new(&self.recent)
                                                    .small()
                                                    .accessibility_label("Recent dispatches"),
                                            )
                                            .into_any_element()
                                    } else {
                                        empty("No recent dispatches").into_any_element()
                                    }),
                            ),
                    ),
            )
    }
}
