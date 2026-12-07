use std::collections::HashMap;

use a2m_model::AssessmentRow;
use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, StyledExt,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle},
    h_flex,
    resizable::{resizable_panel, v_resizable},
    scroll::ScrollableElement,
    skeleton::Skeleton,
    table::{Column, DataTable, TableDelegate, TableEvent, TableState},
    tag::Tag,
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, StateEvent};

struct AssessmentsTable {
    rows: Vec<AssessmentRow>,
    columns: Vec<Column>,
}

impl AssessmentsTable {
    fn new(rows: Vec<AssessmentRow>, rem: Pixels) -> Self {
        Self {
            rows,
            columns: vec![
                Column::new("id", "ID").width(rems(16.).to_pixels(rem)),
                Column::new("state", "State").width(rems(9.).to_pixels(rem)),
                Column::new("project", "Project").width(rems(12.).to_pixels(rem)),
                Column::new("revision", "Revision")
                    .width(rems(6.).to_pixels(rem))
                    .text_right(),
            ],
        }
    }

    fn row_id(&self, row_ix: usize) -> Option<SharedString> {
        self.rows
            .get(row_ix)
            .map(|row| SharedString::from(row.id.clone()))
    }
}

impl TableDelegate for AssessmentsTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_tr(
        &mut self,
        row_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        if let Some(row) = self.rows.get(row_ix) {
            div().id(SharedString::from(format!("assessment-row-{}", row.id)))
        } else {
            // TableState calls render_tr past rows.len() to paint non-interactive filler lines.
            div().id(("assessment-filler", row_ix))
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row = &self.rows[row_ix];
        match self.columns[col_ix].key.as_ref() {
            "id" => div().child(row.id.clone()).into_any_element(),
            "state" => h_flex()
                .child(render_state_tag(&row.state))
                .into_any_element(),
            "project" => div()
                .child(display_or_dash(&row.project))
                .into_any_element(),
            "revision" => div()
                .child(display_or_dash(&row.revision))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let row = self.rows.get(row_ix)?;
        let value = match self.columns.get(col_ix)?.key.as_ref() {
            "id" => row.id.clone(),
            "state" => sentence_label(&row.state),
            "project" => display_or_dash(&row.project),
            "revision" => display_or_dash(&row.revision),
            _ => return None,
        };
        Some(value.into())
    }
}

pub struct AssessmentsView {
    state: Entity<AppState>,
    table: Entity<TableState<AssessmentsTable>>,
    selected_id: Option<SharedString>,
    selection_cleared: bool,
    _state_subscription: Subscription,
    _table_subscription: Subscription,
}

impl AssessmentsView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = state.read(cx).assessments().to_vec();
        let selected_id = rows.first().map(|row| SharedString::from(row.id.clone()));
        let rem = cx.theme().font_size;
        let table = cx.new(|cx| {
            let mut table = TableState::new(AssessmentsTable::new(rows, rem), window, cx)
                .row_selectable(true)
                .col_selectable(false)
                .col_movable(false)
                .sortable(false);
            if selected_id.is_some() {
                table.set_selected_row(0, cx);
            }
            table
        });

        let table_subscription =
            cx.subscribe(&table, |this, table, event: &TableEvent, cx| match event {
                TableEvent::SelectRow(ix) => {
                    let next_id = table.read(cx).delegate().row_id(*ix);
                    if this.selected_id != next_id || this.selection_cleared {
                        this.selected_id = next_id;
                        this.selection_cleared = false;
                        cx.notify();
                    }
                }
                TableEvent::ClearSelection if this.selected_id.is_some() => {
                    this.selected_id = None;
                    this.selection_cleared = true;
                    cx.notify();
                }
                _ => {}
            });

        let state_subscription = cx.subscribe(state, |this, state, _: &StateEvent, cx| {
            let rows = state.read(cx).assessments().to_vec();
            this.sync_rows(rows, cx);
        });

        Self {
            state: state.clone(),
            table,
            selected_id,
            selection_cleared: false,
            _state_subscription: state_subscription,
            _table_subscription: table_subscription,
        }
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected_id.as_deref()
    }

    fn sync_rows(&mut self, rows: Vec<AssessmentRow>, cx: &mut Context<Self>) {
        let next_ix = if rows.is_empty() {
            self.selected_id = None;
            self.selection_cleared = false;
            None
        } else if let Some(ix) = self
            .selected_id
            .as_deref()
            .and_then(|id| rows.iter().position(|row| row.id == id))
        {
            Some(ix)
        } else if !self.selection_cleared {
            self.selected_id = Some(SharedString::from(rows[0].id.clone()));
            Some(0)
        } else {
            None
        };

        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            match next_ix {
                Some(ix) => {
                    if table.selected_row() != Some(ix) {
                        table.set_selected_row(ix, cx);
                    }
                }
                None => {
                    if table.selected_row().is_some() {
                        table.clear_selection(cx);
                    }
                }
            }
        });
        cx.notify();
    }

    fn render_detail(&self, rows: &[AssessmentRow], cx: &App) -> impl IntoElement {
        let selected = self
            .selected_id()
            .and_then(|id| rows.iter().find(|row| row.id == id));

        let Some(row) = selected else {
            return div()
                .id("assessment-detail")
                .test_support()
                .role(Role::Region)
                .aria_label("No assessment selected")
                .size_full()
                .min_w_0()
                .min_h_0()
                .flex()
                .p_4()
                .child(render_empty_card(
                    "assessment-detail-empty",
                    IconName::CircleCheck,
                    "No assessment selected",
                    "Select an assessment to view its stages.",
                ))
                .into_any_element();
        };

        let state_text = sentence_label(&row.state);
        let detail_label = format!("{} · {state_text}", row.id);
        let stages = stage_names(&row.stages);
        let mut seen_stages = HashMap::<&str, usize>::new();

        div()
            .id("assessment-detail")
            .test_support()
            .role(Role::Region)
            .aria_label(detail_label)
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .p_4()
                            .gap_4()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(row.id.clone())
                                            .test_text(row.id.clone()),
                                    )
                                    .child(render_state_tag(&row.state)),
                            )
                            .child(
                                v_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Stages")
                                            .test_text("Stages"),
                                    )
                                    .child(if stages.is_empty() {
                                        div()
                                            .id(SharedString::from(format!(
                                                "assessment-stages-empty-{}",
                                                row.id
                                            )))
                                            .test_support()
                                            .aria_label("No stages recorded")
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("No stages recorded")
                                            .into_any_element()
                                    } else {
                                        v_flex()
                                            .id(SharedString::from(format!(
                                                "assessment-stages-{}",
                                                row.id
                                            )))
                                            .test_support()
                                            .role(Role::List)
                                            .aria_label("Stages")
                                            .w_full()
                                            .min_w_0()
                                            .gap_2()
                                            .children(stages.into_iter().map(|stage| {
                                                let occurrence = seen_stages
                                                    .entry(stage)
                                                    .and_modify(|count| *count += 1)
                                                    .or_insert(1);
                                                let stage_id = if *occurrence == 1 {
                                                    format!("stage-{stage}")
                                                } else {
                                                    format!("stage-{stage}-{occurrence}")
                                                };
                                                let label = sentence_label(stage);
                                                h_flex()
                                                    .id(SharedString::from(stage_id))
                                                    .test_support()
                                                    .role(Role::ListItem)
                                                    .aria_label(label.clone())
                                                    .w_full()
                                                    .min_w_0()
                                                    .px_3()
                                                    .py_2()
                                                    .rounded(cx.theme().radius)
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .bg(cx.theme().background)
                                                    .text_sm()
                                                    .text_color(cx.theme().foreground)
                                                    .child(label.clone())
                                                    .test_text(label)
                                            }))
                                            .into_any_element()
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for AssessmentsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.read(cx).status();
        let rows = self.table.read(cx).delegate().rows.clone();

        let content = if rows.is_empty() {
            match status {
                ConnectionStatus::Connecting => v_flex()
                    .id("assessments-loading")
                    .test_support()
                    .role(Role::Status)
                    .aria_label("Loading assessments")
                    .size_full()
                    .p_4()
                    .gap_3()
                    .child(Skeleton::new())
                    .child(Skeleton::new().secondary())
                    .child(Skeleton::new().secondary())
                    .into_any_element(),
                ConnectionStatus::AuthFailed => div()
                    .size_full()
                    .flex()
                    .p_4()
                    .child(render_empty_card(
                        "assessments-error",
                        IconName::CircleAlert,
                        "Couldn't connect to agent2mind",
                        "Check the address and token, then retry.",
                    ))
                    .into_any_element(),
                _ => div()
                    .size_full()
                    .flex()
                    .p_4()
                    .child(render_empty_card(
                        "assessments-empty",
                        IconName::CircleCheck,
                        "No assessments",
                        "Assessments appear here when Hermes checks a task.",
                    ))
                    .into_any_element(),
            }
        } else {
            v_resizable("assessments-split")
                .child(
                    resizable_panel().child(
                        div()
                            .id("assessments-table")
                            .test_support()
                            .size_full()
                            .min_w_0()
                            .min_h_0()
                            .p_4()
                            .child(
                                DataTable::new(&self.table)
                                    .stripe(true)
                                    .accessibility_label("Assessments"),
                            ),
                    ),
                )
                .child(resizable_panel().child(self.render_detail(&rows, cx)))
                .into_any_element()
        };

        v_flex()
            .id("view-assessments")
            .test_support()
            .size_full()
            .min_w_0()
            .min_h_0()
            .when(status == ConnectionStatus::Offline, |view| {
                view.child(
                    div()
                        .px_4()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Offline · Showing last available data")
                        .test_text("Offline · Showing last available data"),
                )
            })
            .child(div().flex_1().min_h_0().min_w_0().child(content))
    }
}

fn render_empty_card(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    description: &'static str,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .role(Role::Status)
        .size_full()
        .flex()
        .child(
            Empty::new().header(
                EmptyHeader::new()
                    .media(
                        EmptyMedia::new()
                            .with_variant(EmptyMediaVariant::Icon)
                            .child(Icon::new(icon)),
                    )
                    .title(
                        EmptyTitle::new().child(
                            div()
                                .id(SharedString::from(format!("{id}-title")))
                                .test_support()
                                .aria_label(title)
                                .child(title),
                        ),
                    )
                    .description(
                        EmptyDescription::new().child(
                            div()
                                .id(SharedString::from(format!("{id}-description")))
                                .test_support()
                                .aria_label(description)
                                .child(description),
                        ),
                    ),
            ),
        )
}

fn render_state_tag(state: &str) -> Tag {
    let normalized = state.trim().to_ascii_lowercase();
    let tag = match normalized.as_str() {
        "failed" | "error" | "rejected" => Tag::danger(),
        "blocked" | "escalated" | "needs-revision" | "needs_revision" | "stale" | "unavailable" => {
            Tag::warning()
        }
        _ => Tag::secondary(),
    };
    let label = sentence_label(state);
    tag.small()
        .text_sm()
        .child(div().child(label.clone()).test_text(label))
}

fn display_or_dash(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "—".into()
    } else {
        trimmed.into()
    }
}

pub fn stage_names(stages: &str) -> Vec<&str> {
    stages
        .split(',')
        .map(str::trim)
        .filter(|stage| !stage.is_empty())
        .collect()
}

pub fn sentence_label(raw: &str) -> String {
    let words: Vec<&str> = raw
        .trim()
        .split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return "Unknown".into();
    }
    words
        .into_iter()
        .enumerate()
        .map(|(ix, word)| {
            if word.eq_ignore_ascii_case("jev") {
                "JEV".into()
            } else if word.eq_ignore_ascii_case("hermes") {
                "Hermes".into()
            } else if word.eq_ignore_ascii_case("claude") {
                "Claude".into()
            } else if ix == 0 {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(chars.as_str());
                        out
                    }
                    None => String::new(),
                }
            } else {
                word.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{AssessmentRow, AssessmentsTable, AssessmentsView, sentence_label, stage_names};
    use crate::state::AppState;
    use gpui_kit::component::ActiveTheme;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext, TextAlign};

    #[gpui_kit::test]
    fn revision_column_is_right_aligned(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            let table = AssessmentsTable::new(Vec::new(), cx.theme().font_size);
            let revision = table
                .columns
                .iter()
                .find(|column| column.key == "revision")
                .unwrap();
            assert_eq!(revision.align, TextAlign::Right);
        });
    }

    #[test]
    fn formats_labels_and_stages_without_inventing_values() {
        assert_eq!(sentence_label("ready"), "Ready");
        assert_eq!(sentence_label("decision-review"), "Decision review");
        assert_eq!(sentence_label("jev_check"), "JEV check");
        assert_eq!(sentence_label(""), "Unknown");
        assert_eq!(
            stage_names("local, verification"),
            vec!["local", "verification"]
        );
        assert!(stage_names(" , ").is_empty());
    }

    #[gpui_kit::test]
    fn re_resolves_selected_assessment_by_domain_id_across_reordering(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let state = cx.new(AppState::sample);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::open_window(crate::views::window_options(cx), cx, |window, cx| {
                cx.new(|cx| AssessmentsView::new(&state, window, cx))
            })
            .expect("open assessments window")
        });

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("assessment-row-assessment-sample-delivery", cx);
            assert_eq!(
                window
                    .find("assessment-row-assessment-sample-delivery")
                    .selected(),
                Some(true)
            );
        })
        .expect("select second assessment");

        view.update(cx, |view, cx| {
            view.sync_rows(
                vec![
                    AssessmentRow {
                        id: "assessment-newest".into(),
                        state: "verifying".into(),
                        project: "open-agent2mind".into(),
                        revision: "3".into(),
                        stages: "local, evidence, verification".into(),
                    },
                    AssessmentRow {
                        id: "assessment-sample-client".into(),
                        state: "ready".into(),
                        project: "open-agent2mind".into(),
                        revision: "1".into(),
                        stages: "local".into(),
                    },
                    AssessmentRow {
                        id: "assessment-sample-delivery".into(),
                        state: "executing".into(),
                        project: "open-agent2mind".into(),
                        revision: "2".into(),
                        stages: "local, verification, jev".into(),
                    },
                ],
                cx,
            );
        });
        cx.run_until_parked();

        cx.update(|cx| {
            let view = view.read(cx);
            assert_eq!(view.selected_id(), Some("assessment-sample-delivery"));
            assert_eq!(view.table.read(cx).selected_row(), Some(2));
        });

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window
                    .find("assessment-row-assessment-sample-delivery")
                    .selected(),
                Some(true)
            );
            assert_eq!(
                window.find("assessment-row-assessment-newest").selected(),
                Some(false)
            );
            assert_eq!(
                window.find("assessment-detail").label(),
                Some("assessment-sample-delivery · Executing")
            );
            assert_eq!(window.find("stage-jev").label(), Some("JEV"));
        })
        .expect("verify selection followed domain id to new index");
    }
}
