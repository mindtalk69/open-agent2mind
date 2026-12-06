use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{
    h_flex,
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::sample::{self, FleetRow};

struct FleetTable {
    rows: Vec<FleetRow>,
    columns: Vec<Column>,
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

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row = &self.rows[row];
        match col {
            0 => row.agent.clone(),
            1 => row.model.clone(),
            2 => row.lane.clone(),
            3 => if row.ready { "Yes" } else { "No" }.into(),
            4 => if row.busy { "Yes" } else { "No" }.into(),
            _ => row.provider.clone(),
        }
    }
}

pub struct FleetView {
    table: Entity<TableState<FleetTable>>,
}

impl FleetView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delegate = FleetTable {
            rows: sample::fleet().expect("embedded fleet sample must parse"),
            columns: [
                ("agent", "Agent", 110.),
                ("model", "Model", 290.),
                ("lane", "Lane", 180.),
                ("ready", "Ready", 70.),
                ("busy", "Busy", 70.),
                ("provider", "Provider", 160.),
            ]
            .map(|(key, label, width)| Column::new(key, label).width(width))
            .into(),
        };
        Self {
            table: cx.new(|cx| TableState::new(delegate, window, cx)),
        }
    }
}

impl Render for FleetView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("view-fleet")
            .test_support()
            .size_full()
            .p_4()
            .gap_3()
            .child("Fleet")
            .child(
                h_flex()
                    .gap_6()
                    .child("Claude · orchestrator")
                    .child("Hermes · dispatch")
                    .child("JEV · checks"),
            )
            .child(
                div()
                    .id("fleet-table")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .child(
                        DataTable::new(&self.table)
                            .stripe(true)
                            .accessibility_label("Worker fleet"),
                    ),
            )
    }
}
