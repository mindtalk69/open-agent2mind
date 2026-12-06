use std::rc::Rc;

use a2m_api::Task;
use a2m_model::{LiveStore, live_rows};
use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex, v_virtual_list,
};
use gpui_kit::{prelude::*, *};

struct LiveTable {
    rows: Vec<Task>,
    columns: Vec<Column>,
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

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let task = &self.rows[row];
        match col {
            0 => task.stage_label.clone(),
            1 => task.agent.clone().unwrap_or_else(|| "—".into()),
            2 => task.task_type.clone().unwrap_or_else(|| "—".into()),
            3 => task.label.clone(),
            _ => elapsed(task),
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
    table: Entity<TableState<LiveTable>>,
    lines: Vec<String>,
    line_sizes: Rc<Vec<Size<Pixels>>>,
}

impl LiveView {
    pub fn new(store: &LiveStore, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delegate = LiveTable {
            rows: live_rows(store).into_iter().cloned().collect(),
            columns: [
                ("state", "State", 150.),
                ("agent", "Agent", 100.),
                ("type", "Task type", 130.),
                ("label", "Label", 340.),
                ("elapsed", "Elapsed", 120.),
            ]
            .map(|(key, label, width)| Column::new(key, label).width(width))
            .into(),
        };
        Self {
            table: cx.new(|cx| TableState::new(delegate, window, cx)),
            lines: (1..=500)
                .map(|n| format!("[00:00:01] worker: line {n}"))
                .collect(),
            line_sizes: Rc::new(vec![size(px(800.), px(24.)); 500]),
        }
    }
}

impl Render for LiveView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("view-live")
            .test_support()
            .size_full()
            .p_4()
            .gap_3()
            .child("Live runs")
            .child(
                div()
                    .h(px(240.))
                    .child(DataTable::new(&self.table).stripe(true)),
            )
            .child("Worker log · 500 sample lines")
            .child(
                v_virtual_list(
                    cx.entity(),
                    "worker-log",
                    self.line_sizes.clone(),
                    |this, range, _, _| {
                        range
                            .map(|ix| div().h(px(24.)).w_full().child(this.lines[ix].clone()))
                            .collect()
                    },
                )
                .flex_1()
                .min_h_0(),
            )
    }
}
