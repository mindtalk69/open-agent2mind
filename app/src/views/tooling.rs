//! Read-only installation facts for project tools and agent registrations.

use gpui_kit::base::{StyledExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, h_flex,
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, ProjectTooling, StateEvent, ToolState};

struct ProjectToolsTable {
    rows: Vec<ProjectTooling>,
    columns: Vec<Column>,
}

impl ProjectToolsTable {
    fn tool(&self, row: usize, col: usize) -> &ToolState {
        let project = &self.rows[row];
        match col {
            1 => &project.rtk,
            2 => &project.codex_hook,
            3 => &project.exploration_policy,
            _ => &project.jcodemunch,
        }
    }

    fn cell_text(&self, row: usize, col: usize) -> &str {
        if col == 0 {
            return &self.rows[row].project;
        }
        match self.tool(row, col) {
            ToolState::Installed => "Installed",
            ToolState::Missing => "Missing",
            ToolState::Outdated => "Outdated",
            ToolState::Unknown => "—",
        }
    }
}

impl TableDelegate for ProjectToolsTable {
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
            "tooling-project-{}",
            self.rows[row].project
        )))
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col).to_owned().into())
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .when(col != 0, |cell| {
                cell.text_color(match self.tool(row, col) {
                    ToolState::Installed => cx.theme().success,
                    ToolState::Missing => cx.theme().danger,
                    ToolState::Outdated => cx.theme().warning,
                    ToolState::Unknown => cx.theme().muted_foreground,
                })
            })
            .child(self.cell_text(row, col).to_owned())
    }
}

pub struct ToolingView {
    state: Entity<AppState>,
    table: Entity<TableState<ProjectToolsTable>>,
    _subscription: Subscription,
}

impl ToolingView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(
                ProjectToolsTable {
                    rows: state.read(cx).project_tooling().to_vec(),
                    columns: [
                        ("project", "Project", 14.),
                        ("rtk", "RTK.md", 9.),
                        ("codex-hook", "Codex hook", 10.),
                        ("exploration-policy", "Exploration policy", 13.),
                        ("jcodemunch", "jCodeMunch", 10.),
                    ]
                    .map(|(key, title, width)| {
                        Column::new(key, title).width(rems(width).to_pixels(window.rem_size()))
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(false)
        });
        let subscription = cx.subscribe(state, |this, state, _: &StateEvent, cx| {
            let rows = state.read(cx).project_tooling().to_vec();
            this.table.update(cx, |table, cx| {
                table.delegate_mut().rows = rows;
                table.refresh(cx);
                cx.notify();
            });
            cx.notify();
        });
        Self {
            state: state.clone(),
            table,
            _subscription: subscription,
        }
    }
}

impl Render for ToolingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let missing = state
            .project_tooling()
            .iter()
            .filter(|row| {
                [
                    &row.rtk,
                    &row.codex_hook,
                    &row.exploration_policy,
                    &row.jcodemunch,
                ]
                .contains(&&ToolState::Missing)
            })
            .count();
        let unregistered = state
            .agent_tooling()
            .iter()
            .filter(|agent| !agent.registered)
            .count();
        v_flex()
            .id("view-tooling")
            .test_support()
            .size_full().min_h_0().min_w_0()
            .bg(cx.theme().background).text_color(cx.theme().foreground)
            .child(v_flex().p_4().gap_1()
                .child(div().text_xl().font_semibold().child("Tooling"))
                .child(div().text_color(cx.theme().muted_foreground).child("Helper tools installed across projects and agents. Checks confirm files and servers exist, not session usage."))
                .when(state.status() == ConnectionStatus::Offline, |header| header.child(
                    div().text_color(cx.theme().muted_foreground).child("Offline · Showing last available data".test_text("Offline · Showing last available data"))
                )))
            .child(v_flex().id("tooling-content").flex_1().min_h_0().overflow_y_scroll()
                .child(v_flex().p_4().gap_6()
                    .child(v_flex().gap_2()
                        .child(h_flex().gap_3()
                            .child(div().font_semibold().child("Project tools"))
                            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("Missing on {missing} projects").test_text(format!("Missing on {missing} projects")))))
                        .child(if state.project_tooling().is_empty() {
                            div().p_4().child("No project tools".test_text("No project tools")).into_any_element()
                        } else {
                            div().id("project-tools-table").test_support().h(rems(26.)).min_w_0()
                                .child(DataTable::new(&self.table).accessibility_label("Project tools")).into_any_element()
                        }))
                    .child(v_flex().gap_2()
                        .child(h_flex().gap_3()
                            .child(div().font_semibold().child("TokenEconomizer by agent"))
                            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("Not registered on {unregistered} agents").test_text(format!("Not registered on {unregistered} agents")))))
                        .when(state.agent_tooling().is_empty(), |section| section.child("No agent registrations".test_text("No agent registrations")))
                        .child(h_flex().flex_wrap().gap_2().children(state.agent_tooling().iter().map(|agent| {
                            let status = if agent.registered { "Registered" } else { "Not registered" };
                            v_flex().id(SharedString::from(format!("tooling-agent-{}", agent.agent)))
                                .test_support().role(Role::Group).aria_label(format!("{} · {status}", agent.agent))
                                .w(rems(13.)).p_3().gap_1().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                                .child(agent.agent.clone().test_text(agent.agent.clone()))
                                .child(div().text_sm().text_color(if agent.registered { cx.theme().success } else { cx.theme().danger })
                                    .child(status.test_text(status)))
                        }))))))
    }
}
