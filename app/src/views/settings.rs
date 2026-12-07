//! Read-only orchestrator profiles and a local, unsaved rule preview.

use gpui_kit::base::{StyledExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Disableable, Selectable,
    button::{Button, ButtonVariants},
    h_flex,
    select::{Select, SelectEvent, SelectState},
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{
    AppState, ConnectionStatus, OrchestratorProfile, OrchestratorRule, RuleWhen, StateEvent,
    rule_matches,
};

const TASK_TYPES: [&str; 10] = [
    "ui",
    "docs",
    "tests",
    "core",
    "api",
    "perf",
    "tail",
    "migration",
    "research",
    "review",
];

struct ProfilesTable {
    rows: Vec<OrchestratorProfile>,
    columns: Vec<Column>,
}

impl ProfilesTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let profile = &self.rows[row];
        let value = match col {
            0 => format!(
                "{}{}",
                profile.id,
                if profile.is_default { " (default)" } else { "" }
            ),
            1 => profile.runtime.clone(),
            2 => profile.model.clone(),
            3 => profile.role_check.clone(),
            _ => profile.projects.to_string(),
        };
        if value.is_empty() {
            "—".into()
        } else {
            value
        }
    }
}

impl TableDelegate for ProfilesTable {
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
            "orchestrator-profile-{}",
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

fn rule_sentence(rule: &OrchestratorRule) -> String {
    let condition = match &rule.when {
        RuleWhen::Project(project) => format!("Project is {project}"),
        RuleWhen::TaskType(types) => format!("Task type is {}", types.join(" or ")),
        RuleWhen::TaskTypeAndDifficulty(types, difficulty) => format!(
            "Task type is {}, and difficulty is {difficulty}",
            types.join(" or ")
        ),
        RuleWhen::Anything => "Anything else".into(),
    };
    format!("{condition} → {}", rule.profile)
}

pub struct SettingsView {
    state: Entity<AppState>,
    profiles: Entity<TableState<ProfilesTable>>,
    project: Entity<SelectState<Vec<SharedString>>>,
    task_type: Entity<SelectState<Vec<SharedString>>>,
    difficulty: Entity<SelectState<Vec<SharedString>>>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let profiles = cx.new(|cx| {
            TableState::new(
                ProfilesTable {
                    rows: state.read(cx).orchestrator_profiles().to_vec(),
                    columns: [
                        ("profile", "Profile", 14.),
                        ("runtime", "Runtime", 10.),
                        ("model", "Model", 17.),
                        ("role-check", "Role check", 21.),
                        ("projects", "Projects", 6.),
                    ]
                    .map(|(key, title, width)| {
                        Column::new(key, title)
                            .width(rems(width).to_pixels(window.rem_size()))
                            .when(key == "projects", |column| column.text_right())
                    })
                    .into(),
                },
                window,
                cx,
            )
            .row_selectable(false)
        });
        let project = cx.new(|cx| {
            let items: Vec<SharedString> = state
                .read(cx)
                .projects()
                .iter()
                .map(|project| project.name.clone().into())
                .collect();
            let mut select = SelectState::new(items.clone(), None, window, cx);
            if let Some(first) = items.first() {
                select.set_selected_value(first, window, cx);
            }
            select
        });
        let task_type = cx.new(|cx| {
            let mut select = SelectState::new(
                TASK_TYPES.map(SharedString::from).to_vec(),
                None,
                window,
                cx,
            );
            select.set_selected_value(&SharedString::from("core"), window, cx);
            select
        });
        let difficulty = cx.new(|cx| {
            let mut select = SelectState::new(
                vec![
                    SharedString::from("moderate"),
                    SharedString::from("difficult"),
                ],
                None,
                window,
                cx,
            );
            select.set_selected_value(&SharedString::from("moderate"), window, cx);
            select
        });
        let subscriptions = vec![
            cx.subscribe(&project, |_, _, _: &SelectEvent<Vec<SharedString>>, cx| {
                cx.notify()
            }),
            cx.subscribe(
                &task_type,
                |_, _, _: &SelectEvent<Vec<SharedString>>, cx| cx.notify(),
            ),
            cx.subscribe(
                &difficulty,
                |_, _, _: &SelectEvent<Vec<SharedString>>, cx| cx.notify(),
            ),
            cx.subscribe_in(state, window, |this, state, _: &StateEvent, window, cx| {
                let rows = state.read(cx).orchestrator_profiles().to_vec();
                let items: Vec<SharedString> = state
                    .read(cx)
                    .projects()
                    .iter()
                    .map(|project| project.name.clone().into())
                    .collect();
                this.profiles.update(cx, |table, cx| {
                    table.delegate_mut().rows = rows;
                    table.refresh(cx);
                    cx.notify();
                });
                this.project.update(cx, |select, cx| {
                    select.set_items(items.clone(), window, cx);
                    if select.selected_value().is_none()
                        && let Some(first) = items.first()
                    {
                        select.set_selected_value(first, window, cx);
                    }
                });
                cx.notify();
            }),
        ];
        Self {
            state: state.clone(),
            profiles,
            project,
            task_type,
            difficulty,
            _subscriptions: subscriptions,
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let project: Option<SharedString> = self.project.read(cx).selected_value().cloned();
        let task_type: Option<SharedString> = self.task_type.read(cx).selected_value().cloned();
        let difficulty: Option<SharedString> = self.difficulty.read(cx).selected_value().cloned();
        let matched = project
            .as_ref()
            .zip(task_type.as_ref())
            .zip(difficulty.as_ref())
            .and_then(|((project, task_type), difficulty)| {
                rule_matches(state.orchestrator_rules(), project, task_type, difficulty)
            });
        let result = matched.map_or_else(
            || "No matching rule · —".into(),
            |ix| {
                format!(
                    "Rule {} · {} would lead",
                    ix + 1,
                    state.orchestrator_rules()[ix].profile
                )
            },
        );
        h_flex().id("view-settings").test_support().items_stretch().size_full().min_h_0().min_w_0()
            .bg(cx.theme().background).text_color(cx.theme().foreground)
            .child(v_flex().w(rems(17.)).flex_shrink_0().p_4().gap_2().border_r_1().border_color(cx.theme().border)
                .child(div().text_xl().font_semibold().mb_2().child("Settings"))
                .child(v_flex().id("settings-sections").test_support().role(Role::List).gap_2().children([
                    ("general", "General"), ("appearance", "Appearance"), ("orchestrators", "Orchestrators"),
                    ("hermes", "Hermes JEV and reviewer"), ("dispatch", "Dispatch policy"),
                    ("connection", "Connection"), ("notifications", "Notifications"),
                ].map(|(key, title)| {
                    let available = key == "orchestrators";
                    v_flex().id(SharedString::from(format!("settings-entry-{key}")))
                        .test_support().role(Role::ListItem).aria_selected(available).gap_1()
                        .child(Button::new(SharedString::from(format!("settings-section-{key}"))).ghost()
                            .label(title).selected(available).disabled(!available).w_full()
                            .on_click(|_, _, _| {}))
                        .when(!available, |row| row.child(div().px_3().text_sm().text_color(cx.theme().muted_foreground)
                            .child("Not in this version".test_text("Not in this version"))))
                }))))
            .child(v_flex().id("orchestrator-content").flex_1().min_w_0().min_h_0().overflow_y_scroll()
                .child(v_flex().p_4().gap_6()
                    .child(v_flex().gap_1().child(div().text_xl().font_semibold().child("Orchestrators"))
                        .child(div().text_color(cx.theme().muted_foreground).child("Profiles and ordered rules choose which profile leads. Preview a task without saving changes."))
                        .when(state.status() == ConnectionStatus::Offline, |header| header.child(div().text_color(cx.theme().muted_foreground)
                            .child("Offline · Showing last available data".test_text("Offline · Showing last available data")))))
                    .child(v_flex().gap_2().child(div().font_semibold().child("Profiles"))
                        .child(if state.orchestrator_profiles().is_empty() {
                            div().child("No profiles".test_text("No profiles")).into_any_element()
                        } else {
                            div().id("orchestrator-profiles").test_support().h(rems(13.)).min_w_0()
                                .child(DataTable::new(&self.profiles).accessibility_label("Orchestrator profiles")).into_any_element()
                        }))
                    .child(v_flex().id("orchestrator-rules").test_support().role(Role::List).gap_2()
                        .child(div().font_semibold().child("Which profile leads"))
                        .child(div().text_color(cx.theme().muted_foreground).child("The first matching rule wins."))
                        .when(state.orchestrator_rules().is_empty(), |rules| rules.child("No routing rules".test_text("No routing rules")))
                        .children(state.orchestrator_rules().iter().enumerate().map(|(ix, rule)| {
                            let sentence = format!("{}. {}", ix + 1, rule_sentence(rule));
                            div().id(SharedString::from(format!("orchestrator-rule-{}-{:?}", rule.profile, rule.when)))
                                .test_support().role(Role::ListItem).aria_label(sentence.clone()).aria_selected(matched == Some(ix))
                                .p_3().rounded(cx.theme().radius)
                                .when(matched == Some(ix), |row| row.bg(cx.theme().list_active).font_semibold())
                                .child(sentence.clone().test_text(sentence))
                        })))
                    .child(v_flex().p_4().gap_3().border_1().border_color(cx.theme().border).rounded(cx.theme().radius)
                        .child(div().font_semibold().child("Try it"))
                        .child(h_flex().items_start().flex_wrap().gap_3()
                            .child(v_flex().w(rems(16.)).gap_1().child("Project")
                                .child(Select::new(&self.project).id("try-project").accessibility_label("Project").placeholder("—").disabled(state.projects().is_empty()).w_full()))
                            .child(v_flex().w(rems(10.)).gap_1().child("Task type")
                                .child(Select::new(&self.task_type).id("try-task-type").accessibility_label("Task type").w_full()))
                            .child(v_flex().w(rems(10.)).gap_1().child("Difficulty")
                                .child(Select::new(&self.difficulty).id("try-difficulty").accessibility_label("Difficulty").w_full())))
                        .child(div().id("try-result").test_support().role(Role::Status).aria_label(result.clone())
                            .child(result.clone().test_text(result))))))
    }
}
