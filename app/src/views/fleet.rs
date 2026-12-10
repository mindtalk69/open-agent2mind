use gpui_kit::base::{StyledExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, Sizable,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    input::{Input, InputEvent, InputState},
    resizable::{h_resizable, resizable_panel},
    skeleton::Skeleton,
    tab::{Tab, TabBar},
    table::{Column, ColumnSort, DataTable, TableDelegate, TableEvent, TableState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AgentStatus, AppState, ConnectionStatus, DispatchResult, FleetRow, StateEvent};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FleetFilter {
    All,
    Ready,
    Drift,
    NeedsSetup,
}

impl FleetFilter {
    const ALL: [Self; 4] = [Self::All, Self::Ready, Self::Drift, Self::NeedsSetup];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Ready => "Ready",
            Self::Drift => "Drift",
            Self::NeedsSetup => "Needs setup",
        }
    }

    fn matches(self, row: &FleetRow) -> bool {
        match self {
            Self::All => true,
            Self::Ready => row.status == AgentStatus::Ready,
            Self::Drift => is_drift(row),
            Self::NeedsSetup => row.status == AgentStatus::NeedsSetup,
        }
    }
}

pub(crate) fn is_drift(row: &FleetRow) -> bool {
    row.status == AgentStatus::ModelDrift
}

fn value(text: &str) -> &str {
    if text.is_empty() { "—" } else { text }
}

fn status_label(status: &AgentStatus) -> &'static str {
    match status {
        AgentStatus::Ready => "Ready",
        AgentStatus::ModelDrift => "Model drift",
        AgentStatus::NeedsSetup => "Needs setup",
    }
}

struct FleetTable {
    rows: Vec<FleetRow>,
    // Display positions are separate from incoming order and domain identity.
    order: Vec<usize>,
    columns: Vec<Column>,
    selection_needs_sync: bool,
    filter: FleetFilter,
    query: String,
}

impl FleetTable {
    fn row(&self, ix: usize) -> &FleetRow {
        &self.rows[self.order[ix]]
    }

    fn cell_text(&self, row: usize, col: usize) -> SharedString {
        let row = self.row(row);
        match col {
            0 => value(&row.agent).to_owned().into(),
            1 => status_label(&row.status).into(),
            2 => value(&row.lane).to_owned().into(),
            3 => value(&row.model).to_owned().into(),
            4 => value(&row.provider).to_owned().into(),
            _ => row.merged_7d.map_or_else(
                || "—".into(),
                |(done, total)| format!("{done}/{total}").into(),
            ),
        }
    }

    fn sort_rows(&mut self) {
        self.order = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(ix, row)| {
                (self.filter.matches(row)
                    && [&row.agent, &row.lane, &row.model]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&self.query)))
                .then_some(ix)
            })
            .collect();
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
        self.order.len()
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
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell_text(row, col);
        h_flex()
            .gap_2()
            .when(matches!(col, 0 | 3), |cell| {
                cell.font_family(cx.theme().mono_font_family.clone())
            })
            .when(col == 1, |cell| {
                let color = match self.row(row).status {
                    AgentStatus::Ready => cx.theme().success,
                    AgentStatus::ModelDrift => cx.theme().warning,
                    AgentStatus::NeedsSetup => cx.theme().danger,
                };
                cell.child(div().size_2().rounded_full().bg(color))
            })
            .child(div().child(text.clone()).test_text(text))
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
    query: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl FleetView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = state.read(cx).fleet().to_vec();
        let delegate = FleetTable {
            order: (0..rows.len()).collect(),
            rows,
            selection_needs_sync: false,
            filter: FleetFilter::All,
            query: String::new(),
            columns: [
                ("agent", "Agent", 7.),
                ("status", "Status", 8.),
                ("lane", "Lane", 10.),
                ("model", "Model", 18.),
                ("provider", "Provider", 9.),
                ("merged", "Merged - 7 d", 8.),
            ]
            .map(|(key, label, width)| {
                Column::new(key, label)
                    // Root installs the theme's rem base after view construction.
                    .width(rems(width).to_pixels(cx.theme().font_size))
                    .when(matches!(key, "agent" | "lane"), Column::sortable)
                    .when(key == "merged", |column| column.text_right())
            })
            .into(),
        };
        let table = cx.new(|cx| {
            TableState::new(delegate, window, cx)
                .row_selectable(true)
                .col_movable(false)
        });
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter agent, lane or model"));
        let subscriptions = vec![
            cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = input.read(cx).value().to_lowercase();
                    this.table
                        .update(cx, |table, _| table.delegate_mut().query = query);
                    this.refresh(true, cx);
                }
            }),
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
                    this.sync_selection(false, cx);
                }
            }),
            cx.subscribe(state, |this, _, _: &StateEvent, cx| {
                let select_first =
                    this.selected_id.is_some() || this.table.read(cx).delegate().rows.is_empty();
                this.refresh(select_first, cx);
            }),
        ];
        let mut this = Self {
            state: state.clone(),
            table,
            selected_id: None,
            query,
            _subscriptions: subscriptions,
        };
        this.sync_selection(true, cx);
        this
    }

    fn sync_selection(&mut self, select_first: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate();
            let selected = self
                .selected_id
                .as_ref()
                .and_then(|id| {
                    delegate
                        .order
                        .iter()
                        .position(|ix| delegate.rows[*ix].agent == id.as_ref())
                })
                .or_else(|| (select_first && !delegate.order.is_empty()).then_some(0));
            self.selected_id = selected.map(|ix| delegate.row(ix).agent.clone().into());
            if table.selected_row() != selected {
                if let Some(ix) = selected {
                    table.set_selected_row(ix, cx);
                } else {
                    table.clear_selection(cx);
                }
            }
        });
    }

    fn refresh(&mut self, select_first: bool, cx: &mut Context<Self>) {
        let rows = self.state.read(cx).fleet().to_vec();
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.delegate_mut().sort_rows();
            table.refresh(cx);
            cx.notify();
        });
        self.sync_selection(select_first, cx);
        cx.notify();
    }

    fn detail(&self, cx: &App) -> impl IntoElement {
        let agent = self.selected_id.as_ref().and_then(|id| {
            self.state
                .read(cx)
                .fleet()
                .iter()
                .find(|row| row.agent == id.as_ref())
        });
        let detail = v_flex()
            .id("fleet-detail")
            .test_support()
            .role(Role::Group)
            .aria_label(
                agent
                    .map_or("Fleet detail", |row| row.agent.as_str())
                    .to_owned(),
            )
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll();
        let Some(agent) = agent else {
            return detail.child(
                div()
                    .p_4()
                    .child("Select an agent")
                    .test_text("Select an agent"),
            );
        };
        let has_provider_order = agent.model != "unconfigured" && !agent.provider_order.is_empty();
        let dispatches = self
            .state
            .read(cx)
            .recent_dispatches()
            .iter()
            .filter(|dispatch| dispatch.agent == agent.agent)
            .collect::<Vec<_>>();
        detail.child(
            v_flex()
                .p_4()
                .gap_4()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_semibold()
                                .child(agent.agent.clone())
                                .test_text(agent.agent.clone()),
                        )
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(value(&agent.lane).to_owned())
                                .test_text(value(&agent.lane).to_owned()),
                        ),
                )
                .child(detail_field("Model", &agent.model, cx))
                .child(detail_field(
                    "Extra flags",
                    agent.flags.as_deref().unwrap_or("—"),
                    cx,
                ))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_semibold()
                                .child("Provider order")
                                .test_text("Provider order"),
                        )
                        .when(!has_provider_order, |view| {
                            view.child(
                                div()
                                    .child("No provider configured")
                                    .test_text("No provider configured"),
                            )
                        })
                        .children(
                            agent
                                .provider_order
                                .iter()
                                .filter(|_| has_provider_order)
                                .enumerate()
                                .map(|(ix, provider)| {
                                    let label = format!(
                                        "{}. {} · {}",
                                        ix + 1,
                                        value(provider),
                                        if ix == 0 { "default" } else { "fallback" }
                                    );
                                    div()
                                        .id(SharedString::from(format!(
                                            "fleet-provider-{}-{provider}",
                                            agent.agent
                                        )))
                                        .child(label.clone())
                                        .test_text(label)
                                }),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_semibold()
                                .child("Command Hermes will run")
                                .test_text("Command Hermes will run"),
                        )
                        .child(
                            div()
                                .id("fleet-command")
                                .test_support()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().muted)
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(
                                    value(agent.command.as_deref().unwrap_or("Not configured"))
                                        .to_owned(),
                                )
                                .test_text(
                                    value(agent.command.as_deref().unwrap_or("Not configured"))
                                        .to_owned(),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_semibold()
                                .child("Last dispatches")
                                .test_text("Last dispatches"),
                        )
                        .when(dispatches.is_empty(), |view| {
                            view.child(div().child("No dispatches").test_text("No dispatches"))
                        })
                        .children(dispatches.into_iter().map(|dispatch| {
                            let result = match dispatch.result {
                                DispatchResult::Running => "Running",
                                DispatchResult::Merged => "Merged",
                                DispatchResult::Review => "Review",
                                DispatchResult::Held => "Held",
                                DispatchResult::Failed => "Failed",
                                DispatchResult::Queued => "Queued",
                            };
                            let label = format!(
                                "{} · {} · {result}",
                                value(&dispatch.at),
                                value(&dispatch.work)
                            );
                            div()
                                .id(SharedString::from(format!(
                                    "fleet-dispatch-{}-{}-{}",
                                    dispatch.agent, dispatch.at, dispatch.work
                                )))
                                .child(label.clone())
                                .test_text(label)
                        })),
                ),
        )
    }
}

fn detail_field(label: &'static str, text: &str, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(label)
                .test_text(label),
        )
        .child(
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .child(value(text).to_owned())
                .test_text(value(text).to_owned()),
        )
}

impl Render for FleetView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.read(cx).fleet();
        let empty = rows.is_empty();
        let filter = self.table.read(cx).delegate().filter;
        let subtitle = format!(
            "{} agents — coordinators are observed, never dispatched",
            rows.len()
        );
        let tabs = FleetFilter::ALL.map(|filter| {
            Tab::new().label(format!(
                "{} {}",
                filter.label(),
                rows.iter().filter(|row| filter.matches(row)).count()
            ))
        });
        let filters = TabBar::new("fleet-filters")
            .selected_index(
                FleetFilter::ALL
                    .iter()
                    .position(|item| *item == filter)
                    .unwrap_or(0),
            )
            .children(tabs)
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.table.update(cx, |table, _| {
                    table.delegate_mut().filter = FleetFilter::ALL[*ix]
                });
                this.refresh(true, cx);
            }));
        let root = v_flex()
            .id("view-fleet")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .p_4()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .child("Fleet")
                            .test_text("Fleet"),
                    )
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(subtitle.clone())
                            .test_text(subtitle),
                    ),
            )
            .when(
                self.state.read(cx).status() == ConnectionStatus::Offline && !empty,
                |view| {
                    view.child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child("Offline · Showing last available data")
                            .test_text("Offline · Showing last available data"),
                    )
                },
            )
            .child(
                h_flex().gap_3().flex_wrap().child(filters).child(
                    v_flex()
                        .gap_1()
                        .w_64()
                        .child(
                            div()
                                .text_sm()
                                .child("Filter agents")
                                .test_text("Filter agents"),
                        )
                        .child(
                            Input::new(&self.query)
                                .id("fleet-filter")
                                .aria_label("Filter agents")
                                .small(),
                        ),
                ),
            );
        if empty {
            if self.state.read(cx).is_loading() {
                return root
                    .child(
                        v_flex()
                            .id("fleet-loading")
                            .test_support()
                            .role(Role::Status)
                            .aria_label("Loading fleet")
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
                            .title(EmptyTitle::new().child("No agents".test_text("No agents")))
                            .description(EmptyDescription::new().child(
                                "Agents appear here when agent2mind reports a fleet.".test_text(
                                    "Agents appear here when agent2mind reports a fleet.",
                                ),
                            )),
                    ),
                )
                .into_any_element();
        }
        let list = if self.table.read(cx).delegate().order.is_empty() {
            Empty::new()
                .header(
                    EmptyHeader::new()
                        .title(
                            EmptyTitle::new()
                                .child("No matching agents".test_text("No matching agents")),
                        )
                        .description(
                            EmptyDescription::new().child(
                                "Change the status or filter to see agents."
                                    .test_text("Change the status or filter to see agents."),
                            ),
                        ),
                )
                .into_any_element()
        } else {
            DataTable::new(&self.table)
                .small()
                .accessibility_label("Agent fleet")
                .into_any_element()
        };
        let split = h_resizable("fleet-split")
            .child(
                resizable_panel()
                    // Six columns need 60 rem; keep the detail's 20 rem minimum beside them.
                    .size(rems(62.).to_pixels(window.rem_size()))
                    .size_range(rems(24.).to_pixels(window.rem_size())..Pixels::MAX)
                    .child(
                        div()
                            .id("fleet-table")
                            .test_support()
                            .size_full()
                            .min_h_0()
                            .min_w_0()
                            .child(list),
                    ),
            )
            .child(
                resizable_panel()
                    .size_range(rems(20.).to_pixels(window.rem_size())..Pixels::MAX)
                    .child(self.detail(cx)),
            );
        root.child(div().flex_1().min_h_0().min_w_0().child(split))
            .into_any_element()
    }
}
