use std::rc::Rc;

use a2m_api::{Lifecycle, Task};
use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, StyledExt, VirtualListScrollHandle,
    badge::Badge,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    resizable::{resizable_panel, v_resizable},
    table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    v_flex, v_virtual_list,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, StateEvent};

struct LiveTable {
    rows: Vec<Task>,
    columns: Vec<Column>,
}

impl LiveTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let Some(task) = self.rows.get(row) else {
            return String::new();
        };
        match col {
            0 => task.stage_label.clone(),
            1 => task.agent.clone().unwrap_or_else(|| "—".into()),
            2 => task.task_type.clone().unwrap_or_else(|| "—".into()),
            3 => task.label.clone(),
            _ => elapsed(task),
        }
    }
}

impl TableDelegate for LiveTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, ix: usize, _: &App) -> Column {
        self.columns[ix].clone()
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        match self.rows.get(row) {
            Some(task) => div().id(SharedString::from(task.id.clone())),
            None => div().id("runs-spacer"),
        }
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        self.rows
            .get(row)
            .map(|_| SharedString::from(self.cell_text(row, col)))
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(task) = self.rows.get(row) else {
            return div().into_any_element();
        };
        let text = self.cell_text(row, col);
        if col == 0 && matches!(task.lifecycle, Lifecycle::Failed | Lifecycle::Blocked) {
            Badge::new()
                .dot()
                .color(if task.lifecycle == Lifecycle::Failed {
                    cx.theme().danger
                } else {
                    cx.theme().warning
                })
                .child(div().pr_2().child(text))
                .into_any_element()
        } else {
            div().child(text).into_any_element()
        }
    }
}

/// Frozen samples use same-day UTC timestamps; unavailable or unsupported times show an em dash.
/// There is no ticking clock in this offline prototype.
pub fn elapsed(task: &Task) -> String {
    fn utc_seconds(timestamp: &str) -> Option<(&str, u64)> {
        let (day, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
        let mut parts = time.split(':');
        let hours: u64 = parts.next()?.parse().ok()?;
        let minutes: u64 = parts.next()?.parse().ok()?;
        let seconds: u64 = parts.next()?.split('.').next()?.parse().ok()?;
        (hours < 24 && minutes < 60 && seconds < 60 && parts.next().is_none())
            .then_some((day, hours * 3600 + minutes * 60 + seconds))
    }
    let duration = task
        .started_at
        .as_deref()
        .and_then(utc_seconds)
        .and_then(|(day, start)| {
            let (end_day, end) = utc_seconds(task.ended_at.as_deref()?)?;
            (day == end_day).then(|| end.checked_sub(start)).flatten()
        });
    duration.map_or_else(
        || "—".into(),
        |seconds| format!("{}m {:02}s", seconds / 60, seconds % 60),
    )
}

pub struct LiveView {
    state: Entity<AppState>,
    table: Entity<TableState<LiveTable>>,
    selected_id: Option<SharedString>,
    log_scroll: VirtualListScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl LiveView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delegate = LiveTable {
            rows: state.read(cx).runs().into_iter().cloned().collect(),
            columns: [
                ("state", "State", 10.),
                ("agent", "Agent", 7.),
                ("type", "Type", 9.),
                ("label", "Label", 22.),
                ("elapsed", "Elapsed", 8.),
            ]
            .map(|(key, label, width)| {
                Column::new(key, label).width(rems(width).to_pixels(window.rem_size()))
            })
            .into(),
        };
        let table = cx.new(|cx| TableState::new(delegate, window, cx).row_selectable(true));
        let subscriptions = vec![
            cx.subscribe(&table, |this, table, event, cx| {
                if let TableEvent::SelectRow(ix) = event {
                    let id = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*ix)
                        .map(|run| SharedString::from(run.id.clone()));
                    if id != this.selected_id {
                        this.selected_id = id;
                        this.follow_tail(cx);
                        cx.notify();
                    }
                    table.update(cx, |table, cx| table.scroll_to_row(*ix, cx));
                }
            }),
            cx.subscribe(state, |this, _, _: &StateEvent, cx| this.refresh(cx)),
        ];
        let mut this = Self {
            state: state.clone(),
            table,
            selected_id: None,
            log_scroll: VirtualListScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.refresh(cx);
        this
    }

    fn follow_tail(&self, cx: &App) {
        let count = self
            .selected_id
            .as_ref()
            .map_or(0, |id| self.state.read(cx).log(id).len());
        // Use the new line count, rather than the handle's count from the last frame.
        self.log_scroll
            .scroll_to_item(count.saturating_sub(1), ScrollStrategy::Bottom);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let at_tail = self.log_scroll.offset().y <= -self.log_scroll.max_offset().y;
        let rows: Vec<Task> = self.state.read(cx).runs().into_iter().cloned().collect();
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| rows.iter().position(|run| run.id == id.as_ref()))
            .or_else(|| (!rows.is_empty()).then_some(0));
        let id = selected.map(|ix| SharedString::from(rows[ix].id.clone()));
        let selection_changed = self.selected_id != id;
        self.selected_id = id;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            if let Some(ix) = selected {
                if table.selected_row() != Some(ix) {
                    table.set_selected_row(ix, cx);
                }
                table.scroll_to_row(ix, cx);
            } else {
                table.clear_selection(cx);
            }
            cx.notify();
        });
        if selection_changed || at_tail {
            self.follow_tail(cx);
        }
        cx.notify();
    }
}

impl Render for LiveView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let offline = self.state.read(cx).status() == ConnectionStatus::Offline;
        let root = v_flex()
            .id("view-runs")
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(
                v_flex()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .gap_1()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .child("Runs")
                            .test_text("Runs"),
                    )
                    .when(offline, |header| {
                        header.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Offline · Showing last available data")
                                .test_text("Offline · Showing last available data"),
                        )
                    }),
            );
        let Some(id) = self.selected_id.clone() else {
            return root
                .child(
                    div()
                        .id("runs-empty")
                        .test_support()
                        .aria_label("No runs yet")
                        .flex_1()
                        .w_full()
                        .child(
                            Empty::new().header(
                                EmptyHeader::new()
                                    .title(EmptyTitle::new().child("No runs yet"))
                                    .description(
                                        EmptyDescription::new()
                                            .child("Runs appear here when a worker starts."),
                                    ),
                            ),
                        ),
                )
                .into_any_element();
        };
        let (line_count, run_label, agent) = {
            let state = self.state.read(cx);
            let line_count = state.log(&id).len();
            let run_label = state
                .run(&id)
                .map(|run| run.label.as_str())
                .filter(|label| !label.is_empty())
                .unwrap_or(id.as_ref())
                .to_owned();
            let agent = state
                .run(&id)
                .and_then(|run| run.agent.clone())
                .unwrap_or_else(|| "—".into());
            (line_count, run_label, agent)
        };
        let selected_run = format!("{agent} · {run_label}");
        let log_header = format!("Log · {run_label} · {line_count} lines");
        // Match h_6 and resolve against the current rem size, including after zoom.
        let line_sizes = Rc::new(vec![
            size(
                Pixels::ZERO,
                rems(1.5).to_pixels(window.rem_size())
            );
            line_count
        ]);
        let log = v_flex()
            .id("run-log")
            .test_support()
            .aria_label(format!("Log for {id}"))
            .flex_1()
            .w_full()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(log_header.clone())
                    .test_text(log_header),
            )
            .child(
                v_virtual_list(
                    cx.entity(),
                    SharedString::from(format!("run-lines-{id}")),
                    line_sizes,
                    |this, range, _, cx| {
                        let state = this.state.read(cx);
                        let lines = this
                            .selected_id
                            .as_ref()
                            .map_or(&[][..], |id| state.log(id));
                        range
                            .filter_map(|ix| lines.get(ix))
                            .map(|line| {
                                div()
                                    .h_6()
                                    .px_3()
                                    .text_sm()
                                    .whitespace_nowrap()
                                    .child(line.clone())
                                    .test_text(line.clone())
                            })
                            .collect()
                    },
                )
                .track_scroll(&self.log_scroll)
                .flex_1()
                .min_h_0(),
            );
        root.child(
            v_resizable("runs-split")
                .child(
                    resizable_panel()
                        .size(rems(14.).to_pixels(window.rem_size()))
                        .size_range(rems(6.).to_pixels(window.rem_size())..Pixels::MAX)
                        .child(
                            div()
                                .id("runs-table")
                                .test_support()
                                .size_full()
                                .min_h_0()
                                .child(DataTable::new(&self.table).stripe(true)),
                        ),
                )
                .child(
                    resizable_panel()
                        .size_range(rems(6.).to_pixels(window.rem_size())..Pixels::MAX)
                        .child(
                            v_flex()
                                .size_full()
                                .min_h_0()
                                .min_w_0()
                                .pt_3()
                                .gap_2()
                                .child(
                                    div()
                                        .id("selected-run")
                                        .test_support()
                                        .aria_label(selected_run.clone())
                                        .px_3()
                                        .flex_shrink_0()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(selected_run.clone())
                                        .test_text(selected_run),
                                )
                                .child(log),
                        ),
                ),
        )
        .into_any_element()
    }
}
