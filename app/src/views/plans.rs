use a2m_api::PlanTask;
use a2m_model::PlanRow;
use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    resizable::{h_resizable, resizable_panel, v_resizable},
    table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, StateEvent};

struct PlansTable {
    rows: Vec<PlanRow>,
    columns: Vec<Column>,
}

impl PlansTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let plan = &self.rows[row];
        match col {
            0 => plan.id.clone(),
            1 => plan.state_label.clone(),
            2 => plan.project.clone(),
            3 => plan.revision.clone(),
            _ => plan.counts.clone(),
        }
    }
}

impl TableDelegate for PlansTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        self.columns[col].clone()
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        div().id(SharedString::from(self.rows[row].id.clone()))
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col).into())
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().child(self.cell_text(row, col))
    }
}

struct TasksTable {
    plan_id: Option<SharedString>,
    rows: Vec<PlanTask>,
    columns: Vec<Column>,
}

impl TasksTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let task = &self.rows[row];
        match col {
            0 => task.id.clone(),
            1 => {
                let mut label = task.state.replace('-', " ");
                if let Some(first) = label.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                label
            }
            2 => task.agent.clone().unwrap_or_else(|| "—".into()),
            _ => task.attempt.map_or_else(|| "—".into(), |n| n.to_string()),
        }
    }
}

impl TableDelegate for TasksTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        self.columns[col].clone()
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        div().id(SharedString::from(format!(
            "plan-task-{}-{}",
            self.plan_id.as_deref().unwrap_or_default(),
            self.rows[row].id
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
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().child(self.cell_text(row, col))
    }
}

pub struct PlansView {
    state: Entity<AppState>,
    table: Entity<TableState<PlansTable>>,
    tasks: Entity<TableState<TasksTable>>,
    selected_id: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl PlansView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(
                PlansTable {
                    rows: Vec::new(),
                    columns: [
                        ("id", "Id", 13.),
                        ("state", "State", 8.),
                        ("project", "Project", 12.),
                        ("revision", "Revision", 6.),
                        ("counts", "Counts", 12.),
                    ]
                    .map(|(key, label, width)| {
                        Column::new(key, label)
                            // Root installs the theme's rem base after view construction.
                            .width(rems(width).to_pixels(cx.theme().font_size))
                            .when(key == "revision", |column| column.text_right())
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(true)
        });
        let tasks = cx.new(|cx| {
            TableState::new(
                TasksTable {
                    plan_id: None,
                    rows: Vec::new(),
                    columns: [
                        ("id", "Id", 12.),
                        ("state", "State", 8.),
                        ("agent", "Agent", 7.),
                        ("attempt", "Attempt", 5.),
                    ]
                    .map(|(key, label, width)| {
                        Column::new(key, label)
                            .width(rems(width).to_pixels(cx.theme().font_size))
                            .when(key == "attempt", |column| column.text_right())
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(false)
        });
        let subscriptions = vec![
            cx.subscribe(&table, |this, table, event, cx| {
                if let TableEvent::SelectRow(ix) = event {
                    let id = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*ix)
                        .map(|row| SharedString::from(row.id.clone()));
                    if this.selected_id != id {
                        this.selected_id = id;
                        this.refresh_tasks(cx);
                        cx.notify();
                    }
                }
            }),
            cx.subscribe(state, |this, _, _: &StateEvent, cx| this.refresh(cx)),
        ];
        let mut this = Self {
            state: state.clone(),
            table,
            tasks,
            selected_id: None,
            _subscriptions: subscriptions,
        };
        this.refresh(cx);
        this
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let rows = self.state.read(cx).plans().to_vec();
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| rows.iter().position(|row| row.id == id.as_ref()))
            .or_else(|| (!rows.is_empty()).then_some(0));
        self.selected_id = selected.map(|ix| SharedString::from(rows[ix].id.clone()));
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            if let Some(ix) = selected {
                if table.selected_row() != Some(ix) {
                    table.set_selected_row(ix, cx);
                }
            } else {
                table.clear_selection(cx);
            }
            cx.notify();
        });
        self.refresh_tasks(cx);
        cx.notify();
    }

    fn refresh_tasks(&mut self, cx: &mut Context<Self>) {
        let rows = self
            .selected_id
            .as_ref()
            .and_then(|id| self.state.read(cx).plan(id))
            .map_or_else(Vec::new, |plan| plan.tasks.clone());
        self.tasks.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            let plan_changed = delegate.plan_id != self.selected_id;
            delegate.plan_id = self.selected_id.clone();
            delegate.rows = rows;
            table.refresh(cx);
            if plan_changed {
                table.clear_selection(cx);
                table.scroll_to_row(0, cx);
            }
            cx.notify();
        });
    }
}

impl Render for PlansView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let offline = self.state.read(cx).status() == ConnectionStatus::Offline;
        let root = v_flex()
            .id("view-plans")
            .test_support()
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
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Plans")
                            .test_text("Plans"),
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
        let Some(id) = &self.selected_id else {
            return root
                .child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(EmptyTitle::new().child("No plans".test_text("No plans")))
                            .description(EmptyDescription::new().child(
                                "Plans appear here when the orchestrator saves one.".test_text(
                                    "Plans appear here when the orchestrator saves one.",
                                ),
                            )),
                    ),
                )
                .into_any_element();
        };
        let plan = self.state.read(cx).plan(id);
        let objective = plan
            .and_then(|plan| plan.objective.clone())
            .unwrap_or_default();
        let label = plan.map_or_else(
            || id.to_string(),
            |plan| {
                format!(
                    "{} · {} · revision {}",
                    plan.id, plan.state_label, plan.revision
                )
            },
        );
        let detail = v_flex()
            .id("plan-detail")
            .test_support()
            .role(Role::Group)
            .aria_label(label.clone())
            .size_full()
            .min_h_0()
            .min_w_0()
            .p_4()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label.clone())
                    .test_text(label),
            )
            .child(div().child(objective.clone()).test_text(objective))
            .child(
                div()
                    .id("plan-tasks-table")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(DataTable::new(&self.tasks).accessibility_label("Plan tasks")),
            );
        let narrow =
            window.viewport_size().width < super::NARROW_WINDOW_WIDTH.to_pixels(window.rem_size());
        let split = if narrow {
            v_resizable("plans-stacked")
        } else {
            h_resizable("plans-split")
        };
        root.child(
            split
                .child(
                    resizable_panel()
                        // The first three list columns total 33 rem; leave room for borders.
                        .size(rems(if narrow { 12. } else { 34. }).to_pixels(window.rem_size()))
                        .size_range(
                            rems(if narrow { 6. } else { 16. }).to_pixels(window.rem_size())
                                ..Pixels::MAX,
                        )
                        .child(
                            div()
                                .id("plans-table")
                                .test_support()
                                .size_full()
                                .min_h_0()
                                .min_w_0()
                                .child(DataTable::new(&self.table).accessibility_label("Plans")),
                        ),
                )
                .child(
                    resizable_panel()
                        .size_range(
                            rems(if narrow { 12. } else { 20. }).to_pixels(window.rem_size())
                                ..Pixels::MAX,
                        )
                        .child(detail),
                ),
        )
        .into_any_element()
    }
}
