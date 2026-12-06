use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    table::{Column, ColumnSort, DataTable, TableDelegate, TableEvent, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, FleetRow, StateEvent};

struct FleetTable {
    rows: Vec<FleetRow>,
    // Display positions are separate from incoming order and domain identity.
    order: Vec<usize>,
    columns: Vec<Column>,
    selection_needs_sync: bool,
}

impl FleetTable {
    fn row(&self, ix: usize) -> &FleetRow {
        &self.rows[self.order[ix]]
    }

    fn cell_text(&self, row: usize, col: usize) -> SharedString {
        let row = self.row(row);
        match col {
            0 => row.agent.clone().into(),
            1 => row.model.clone().into(),
            2 => row.lane.clone().into(),
            3 => if row.ready { "Yes" } else { "No" }.into(),
            4 => if row.busy { "Yes" } else { "No" }.into(),
            _ => row.provider.clone().into(),
        }
    }

    fn sort_rows(&mut self) {
        self.order = (0..self.rows.len()).collect();
        let Some((col, sort)) = self.columns.iter().enumerate().find_map(|(ix, column)| {
            column
                .sort
                .filter(|sort| *sort != ColumnSort::Default)
                .map(|sort| (ix, sort))
        }) else {
            return;
        };
        let rows = &self.rows;
        self.order.sort_by(|a, b| {
            let (a, b) = (&rows[*a], &rows[*b]);
            let order = match col {
                0 => a.agent.cmp(&b.agent),
                _ => a.lane.cmp(&b.lane),
            };
            let order = if sort == ColumnSort::Descending {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| a.agent.cmp(&b.agent))
        });
    }
}

impl TableDelegate for FleetTable {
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
        // DataTable also requests blank filler rows beyond the domain collection.
        match self.order.get(row) {
            Some(ix) => div().id(SharedString::from(self.rows[*ix].agent.clone())),
            None => div().id("fleet-spacer"),
        }
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col))
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell_text(row, col);
        div().child(text.clone()).test_text(text)
    }

    fn perform_sort(
        &mut self,
        col: usize,
        sort: ColumnSort,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        for (ix, column) in self.columns.iter_mut().enumerate() {
            if column.sort.is_some() {
                column.sort = Some(if ix == col { sort } else { ColumnSort::Default });
            }
        }
        self.sort_rows();
        self.selection_needs_sync = true;
    }
}

pub struct FleetView {
    state: Entity<AppState>,
    table: Entity<TableState<FleetTable>>,
    selected_id: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl FleetView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = state.read(cx).fleet().to_vec();
        let delegate = FleetTable {
            order: (0..rows.len()).collect(),
            rows,
            selection_needs_sync: false,
            columns: [
                ("agent", "Agent", 8.),
                ("model", "Model", 20.),
                ("lane", "Lane", 14.),
                ("ready", "Ready", 5.),
                ("busy", "Busy", 5.),
                ("provider", "Provider", 10.),
            ]
            .map(|(key, label, width)| {
                Column::new(key, label)
                    .width(rems(width).to_pixels(window.rem_size()))
                    .when(matches!(key, "agent" | "lane"), Column::sortable)
            })
            .into(),
        };
        let table = cx.new(|cx| {
            TableState::new(delegate, window, cx)
                .row_selectable(true)
                .col_movable(false)
        });
        let subscriptions = vec![
            cx.subscribe(&table, |this, table, event, cx| {
                match event {
                    TableEvent::SelectRow(ix) => {
                        this.selected_id =
                            Some(table.read(cx).delegate().row(*ix).agent.clone().into());
                    }
                    TableEvent::ClearSelection => this.selected_id = None,
                    _ => return,
                }
                cx.notify();
            }),
            // Sorting has no event. Only reconcile after a reorder: unrelated
            // table notifications can arrive before SelectRow is delivered.
            cx.observe(&table, |this, table, cx| {
                let needs_sync = table.update(cx, |table, _| {
                    std::mem::take(&mut table.delegate_mut().selection_needs_sync)
                });
                if needs_sync {
                    this.sync_selection(cx);
                }
            }),
            cx.subscribe(state, |this, _, _: &StateEvent, cx| this.refresh(cx)),
        ];
        Self {
            state: state.clone(),
            table,
            selected_id: None,
            _subscriptions: subscriptions,
        }
    }

    fn sync_selection(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate();
            let selected = self.selected_id.as_ref().and_then(|id| {
                delegate
                    .order
                    .iter()
                    .position(|ix| delegate.rows[*ix].agent == id.as_ref())
            });
            if selected.is_none() {
                self.selected_id = None;
            }
            if table.selected_row() != selected {
                if let Some(ix) = selected {
                    table.set_selected_row(ix, cx);
                } else {
                    table.clear_selection(cx);
                }
            }
        });
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let rows = self.state.read(cx).fleet().to_vec();
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.delegate_mut().sort_rows();
            table.refresh(cx);
            cx.notify();
        });
        self.sync_selection(cx);
        cx.notify();
    }
}

impl Render for FleetView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = self.state.read(cx).fleet().is_empty();
        v_flex()
            .id("view-fleet")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .p_4()
            .gap_3()
            .child(
                h_flex()
                    .gap_6()
                    .flex_wrap()
                    .children(["Claude", "Hermes", "JEV"].map(|name| {
                        h_flex()
                            .id(SharedString::from(format!("coordinator-{name}")))
                            .gap_2()
                            .child(div().child(name).test_text(name))
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("No data")
                                    .test_text("No data"),
                            )
                    })),
            )
            .when(empty, |view| {
                view.child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(
                                EmptyTitle::new()
                                    .child(div().child("No agents").test_text("No agents")),
                            )
                            .description(
                                EmptyDescription::new().child(
                                    div()
                                        .child(
                                            "Agents appear here when agent2mind reports a fleet.",
                                        )
                                        .test_text(
                                            "Agents appear here when agent2mind reports a fleet.",
                                        ),
                                ),
                            ),
                    ),
                )
            })
            .when(!empty, |view| {
                view.child(
                    div()
                        .id("fleet-table")
                        .test_support()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .child(
                            DataTable::new(&self.table)
                                .stripe(true)
                                .accessibility_label("Agent fleet"),
                        ),
                )
            })
    }
}
