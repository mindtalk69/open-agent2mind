use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Sizable,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    skeleton::Skeleton,
    table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, DocPresence, ProjectRow, StateEvent};
#[cfg(not(test))]
use crate::theme::AppThemeExt;

// Existing integration tests include views/mod.rs without the root theme module.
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

const DOC_SPECS: [(&str, &str); 4] = [
    ("S", "Schema"),
    ("I", "Index"),
    ("L", "Log"),
    ("G", "Glossary"),
];

fn format_workers_summary(workers: &[String]) -> String {
    match workers.len() {
        0 => "0".into(),
        1..=3 => format!("{} · {}", workers.len(), workers.join(", ")),
        n => format!("{} · {} +{}", n, workers[..3].join(", "), n - 3),
    }
}

fn format_lanes_label(project: &ProjectRow) -> String {
    if !project.has_lanes {
        "No lanes".into()
    } else if project.stale_lanes > 0 {
        format!("{} stale", project.stale_lanes)
    } else {
        "Up to date".into()
    }
}

fn format_docs_summary(docs: &[DocPresence; 4]) -> String {
    DOC_SPECS
        .iter()
        .zip(docs.iter())
        .map(|((_, name), presence)| {
            let state = match presence {
                DocPresence::Present => "present",
                DocPresence::Missing => "missing",
                DocPresence::Unknown => "unknown",
            };
            format!("{name} {state}")
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn display_or_dash(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.is_empty() { "—" } else { trimmed }
}

struct ProjectsTable {
    rows: Vec<ProjectRow>,
    columns: Vec<Column>,
}

impl ProjectsTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let Some(project) = self.rows.get(row) else {
            return String::new();
        };
        match col {
            0 => display_or_dash(&project.name).into(),
            1 => display_or_dash(&project.orchestrator).into(),
            2 => format_workers_summary(&project.workers),
            3 => DOC_SPECS
                .iter()
                .zip(project.docs.iter())
                .map(|((letter, _), presence)| match presence {
                    DocPresence::Present => (*letter).to_string(),
                    DocPresence::Missing => format!("{letter} (missing)"),
                    DocPresence::Unknown => "—".into(),
                })
                .collect::<Vec<_>>()
                .join(" "),
            4 => format_lanes_label(project),
            _ => if project.in_apply { "Yes" } else { "No" }.into(),
        }
    }
}

impl TableDelegate for ProjectsTable {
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
        match self.rows.get(row) {
            Some(project) => div().id(SharedString::from(project.name.clone())),
            None => div().id("projects-spacer"),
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
        let Some(project) = self.rows.get(row) else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        match col {
            0 => {
                let name = display_or_dash(&project.name).to_string();
                div()
                    .font_family(theme.mono_font_family.clone())
                    .text_sm()
                    .text_color(theme.foreground)
                    .child(name.clone())
                    .test_text(name)
                    .into_any_element()
            }
            1 => {
                let orchestrator = display_or_dash(&project.orchestrator).to_string();
                div()
                    .px_2()
                    .py_0p5()
                    .rounded(cx.radius_sm())
                    .bg(theme.muted)
                    .text_color(theme.foreground)
                    .text_xs()
                    .child(orchestrator.clone())
                    .test_text(orchestrator)
                    .into_any_element()
            }
            2 => {
                let workers = format_workers_summary(&project.workers);
                let color = if project.workers.is_empty() {
                    theme.muted_foreground
                } else {
                    theme.foreground
                };
                div()
                    .text_color(color)
                    .child(workers.clone())
                    .test_text(workers)
                    .into_any_element()
            }
            3 => h_flex()
                .gap_2()
                .children(DOC_SPECS.iter().zip(project.docs.iter()).map(
                    |((letter, name), presence)| {
                        let present = *presence == DocPresence::Present;
                        let color = if !present {
                            theme.muted_foreground
                        } else {
                            theme.success
                        };
                        let id = SharedString::from(format!("doc-{}-{}", project.name, letter));
                        let mut el = div()
                            .id(id)
                            .test_support()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_5()
                            .rounded(cx.radius_sm())
                            .bg(if !present {
                                theme.muted
                            } else {
                                theme.success.opacity(0.15)
                            })
                            .when(present, |chip| {
                                chip.border_1().border_color(theme.success.opacity(0.35))
                            })
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .text_color(color);
                        let (status, text) = match presence {
                            DocPresence::Present => ("present", *letter),
                            DocPresence::Missing => ("missing", *letter),
                            DocPresence::Unknown => ("unknown", "—"),
                        };
                        el = el.aria_label(format!("{name} {status}"));
                        el.child(text).test_text(text)
                    },
                ))
                .into_any_element(),
            4 => {
                let label = format_lanes_label(project);
                let color = if !project.has_lanes {
                    theme.muted_foreground
                } else if project.stale_lanes > 0 {
                    theme.warning
                } else {
                    theme.foreground
                };
                div()
                    .text_color(color)
                    .child(label.clone())
                    .test_text(label)
                    .into_any_element()
            }
            _ => {
                let label = if project.in_apply { "Yes" } else { "No" };
                let color = if project.in_apply {
                    theme.success
                } else {
                    theme.muted_foreground
                };
                div()
                    .text_color(color)
                    .child(label)
                    .test_text(label)
                    .into_any_element()
            }
        }
    }
}

pub struct ProjectsView {
    state: Entity<AppState>,
    table: Entity<TableState<ProjectsTable>>,
    selected_id: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl ProjectsView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(
                ProjectsTable {
                    rows: Vec::new(),
                    columns: [
                        ("project", "Project", 13.),
                        ("orchestrator", "Orchestrator", 10.),
                        ("workers", "Workers", 18.),
                        ("documents", "Documents", 8.),
                        ("lanes", "Lanes", 9.),
                        ("in_apply", "In Apply", 6.),
                    ]
                    .map(|(key, label, width)| {
                        Column::new(key, label).width(rems(width).to_pixels(window.rem_size()))
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(true)
        });
        let subscriptions = vec![
            cx.subscribe(&table, |this, table, event, cx| {
                if let TableEvent::SelectRow(ix) = event {
                    let id = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*ix)
                        .map(|row| SharedString::from(row.name.clone()));
                    if this.selected_id != id {
                        this.selected_id = id;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe(state, |this, _, _: &StateEvent, cx| this.refresh(cx)),
        ];
        let mut this = Self {
            state: state.clone(),
            table,
            selected_id: None,
            _subscriptions: subscriptions,
        };
        this.refresh(cx);
        this
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let rows = self.state.read(cx).projects().to_vec();
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| rows.iter().position(|row| row.name == id.as_ref()));
        self.selected_id = selected.map(|ix| SharedString::from(rows[ix].name.clone()));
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
        cx.notify();
    }
}

impl Render for ProjectsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let projects = self.state.read(cx).projects();
        let selected_project = self
            .selected_id
            .as_ref()
            .and_then(|id| projects.iter().find(|project| project.name == id.as_ref()));
        let offline = self.state.read(cx).status() == ConnectionStatus::Offline;
        let theme = cx.theme();
        let header = v_flex()
            .px_4()
            .pt_4()
            .pb_3()
            .gap_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child("Projects")
                    .test_text("Projects"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Each project picks its workers and an orchestrator profile")
                    .test_text("Each project picks its workers and an orchestrator profile"),
            )
            .when(offline, |header| {
                header.child(
                    div().text_sm().text_color(theme.muted_foreground).child(
                        "Offline · Showing last available data"
                            .test_text("Offline · Showing last available data"),
                    ),
                )
            });

        let root = v_flex()
            .id("view-projects")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(header);

        if projects.is_empty() {
            if self.state.read(cx).is_loading() {
                return root
                    .child(
                        v_flex()
                            .id("projects-loading")
                            .test_support()
                            .role(Role::Status)
                            .aria_label("Loading projects")
                            .size_full()
                            .p_4()
                            .gap_3()
                            .child(Skeleton::new())
                            .child(Skeleton::new().secondary())
                            .child(Skeleton::new().secondary()),
                    )
                    .into_any_element();
            }
            return root
                .child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(EmptyTitle::new().child("No projects".test_text("No projects")))
                            .description(EmptyDescription::new().child(
                                "Projects appear here when agent2mind reports a fleet audit."
                                    .test_text(
                                        "Projects appear here when agent2mind reports a fleet audit.",
                                    ),
                            )),
                    ),
                )
                .into_any_element();
        }

        root.child(
            div()
                .id("projects-table")
                .test_support()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .child(
                    DataTable::new(&self.table)
                        .small()
                        .stripe(true)
                        .accessibility_label("Projects"),
                ),
        )
        .when_some(selected_project, |view, project| {
            let workers_text = if project.workers.is_empty() {
                "Workers (0): —".to_string()
            } else {
                format!(
                    "Workers ({}): {}",
                    project.workers.len(),
                    project.workers.join(", ")
                )
            };
            let docs_text = format!("Documents: {}", format_docs_summary(&project.docs));
            let stale_text = format!(
                "Lanes: {} (stale: {})",
                format_lanes_label(project),
                project.stale_lanes
            );
            let apply_text = format!("In Apply: {}", if project.in_apply { "Yes" } else { "No" });
            view.child(
                v_flex()
                    .id("project-detail")
                    .test_support()
                    .role(Role::Group)
                    .aria_label(project.name.clone())
                    .w_full()
                    .p_4()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.group_box)
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(project.name.clone())
                                    .test_text(project.name.clone()),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(cx.radius_sm())
                                    .bg(theme.muted)
                                    .text_color(theme.foreground)
                                    .text_xs()
                                    .child(project.orchestrator.clone())
                                    .test_text(project.orchestrator.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(apply_text.clone())
                                    .test_text(apply_text),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.foreground)
                            .child(workers_text.clone())
                            .test_text(workers_text),
                    )
                    .child(
                        h_flex()
                            .gap_4()
                            .flex_wrap()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(docs_text.clone())
                                    .test_text(docs_text),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(if project.stale_lanes > 0 {
                                        theme.warning
                                    } else {
                                        theme.muted_foreground
                                    })
                                    .child(stale_text.clone())
                                    .test_text(stale_text),
                            ),
                    ),
            )
        })
        .into_any_element()
    }
}
