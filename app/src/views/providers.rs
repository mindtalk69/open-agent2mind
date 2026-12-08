//! Providers destination: master-detail view of configured LLM providers and their models.

use gpui_kit::base::{ElementExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, IndexPath, Sizable, StyledExt,
    alert::Alert,
    description_list::{DescriptionItem, DescriptionList},
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    input::{Input, InputEvent, InputState},
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    resizable::{h_resizable, resizable_panel},
    scroll::ScrollableElement,
    tab::{Tab, TabBar},
    table::{Column, DataTable, TableDelegate, TableState},
    tag::Tag,
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, KeyState, ModelUse, ProviderRow, StateEvent};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProvidersTab {
    Providers,
    RoutingMatrix,
}

fn key_state_label(state: &KeyState) -> &'static str {
    match state {
        KeyState::Accepted => "Accepted",
        KeyState::Rejected => "Rejected",
        KeyState::Unknown => "Unknown",
    }
}

struct ProvidersList {
    rows: Vec<ProviderRow>,
}

impl ListDelegate for ProvidersList {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let provider = self.rows.get(ix.row)?;
        let state_text = key_state_label(&provider.key_state);
        let dot_color = match provider.key_state {
            KeyState::Accepted => cx.theme().success,
            KeyState::Rejected => cx.theme().danger,
            KeyState::Unknown => cx.theme().muted_foreground,
        };
        let count_text = provider.model_count.to_string();

        Some(
            ListItem::new(SharedString::from(provider.id.clone()))
                .accessibility_label(format!(
                    "{} ({}) · {} · {} models",
                    provider.label, provider.id, state_text, provider.model_count
                ))
                .py_2()
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .truncate()
                                        .text_color(cx.theme().foreground)
                                        .child(provider.label.clone())
                                        .test_text(provider.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .truncate()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(provider.id.clone())
                                        .test_text(provider.id.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .flex_shrink_0()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(div().size(rems(0.5)).rounded_full().bg(dot_color))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(state_text)
                                                .test_text(state_text),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(count_text.clone())
                                        .test_text(count_text),
                                ),
                        ),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        // ListState owns the positional cursor; the view retains the domain id.
    }
}

struct ModelsTable {
    provider_id: Option<SharedString>,
    rows: Vec<ModelUse>,
    columns: Vec<Column>,
}

impl ModelsTable {
    fn cell_text(&self, row: usize, col: usize) -> String {
        let model = &self.rows[row];
        match col {
            0 => model.model.clone(),
            _ => model
                .used_by
                .clone()
                .unwrap_or_else(|| "Unbound".to_owned()),
        }
    }
}

impl TableDelegate for ModelsTable {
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
            Some(model) => div().id(SharedString::from(format!(
                "provider-model-{}-{}",
                self.provider_id.as_deref().unwrap_or_default(),
                model.model
            ))),
            None => div().id("provider-model-spacer"),
        }
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(self.cell_text(row, col).into())
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell_text(row, col);
        div()
            .when(col == 0, |this| {
                this.font_family(cx.theme().mono_font_family.clone())
            })
            .child(text.clone())
            .test_text(text)
    }
}

pub struct ProvidersView {
    state: Entity<AppState>,
    tab: ProvidersTab,
    list: Entity<ListState<ProvidersList>>,
    models: Entity<TableState<ModelsTable>>,
    model_filter: Entity<InputState>,
    selected_id: Option<SharedString>,
    detail_narrow: bool,
    _subscriptions: Vec<Subscription>,
}

impl ProvidersView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| ListState::new(ProvidersList { rows: Vec::new() }, window, cx));
        let models = cx.new(|cx| {
            TableState::new(
                ModelsTable {
                    provider_id: None,
                    rows: Vec::new(),
                    columns: [("model", "Model", 18.), ("used_by", "Used by", 14.)]
                        .map(|(key, label, width)| {
                            Column::new(key, label).width(rems(width).to_pixels(window.rem_size()))
                        })
                        .into(),
                },
                window,
                cx,
            )
            .row_selectable(false)
            .col_movable(false)
        });
        let model_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter models"));

        let subscriptions = vec![
            cx.subscribe(&list, |this, list, _: &ListEvent, cx| {
                let list = list.read(cx);
                let id = list
                    .selected_index()
                    .and_then(|ix| list.delegate().rows.get(ix.row))
                    .map(|row| SharedString::from(row.id.clone()));
                if this.selected_id != id {
                    this.selected_id = id;
                    this.refresh_models(cx);
                    cx.notify();
                }
            }),
            cx.subscribe(&model_filter, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_models(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(state, window, |this, _, _: &StateEvent, window, cx| {
                this.refresh(window, cx);
            }),
        ];

        let mut this = Self {
            state: state.clone(),
            tab: ProvidersTab::Providers,
            list,
            models,
            model_filter,
            selected_id: None,
            detail_narrow: true,
            _subscriptions: subscriptions,
        };
        this.refresh(window, cx);
        this
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.state.read(cx).providers().to_vec();
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|id| rows.iter().position(|row| row.id == id.as_ref()))
            .or_else(|| (!rows.is_empty()).then_some(0));
        self.selected_id = selected.map(|ix| SharedString::from(rows[ix].id.clone()));
        self.list.update(cx, |list, cx| {
            list.delegate_mut().rows = rows;
            list.set_selected_index(selected.map(IndexPath::new), window, cx);
            cx.notify();
        });
        self.refresh_models(cx);
        cx.notify();
    }

    fn refresh_models(&mut self, cx: &mut Context<Self>) {
        let query = self.model_filter.read(cx).value().to_lowercase();
        let rows = self
            .selected_id
            .as_ref()
            .and_then(|id| {
                self.state
                    .read(cx)
                    .providers()
                    .iter()
                    .find(|provider| provider.id == id.as_ref())
            })
            .map(|provider| {
                provider
                    .models
                    .iter()
                    .filter(|model| query.is_empty() || model.model.to_lowercase().contains(&query))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        self.models.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            let provider_changed = delegate.provider_id != self.selected_id;
            delegate.provider_id = self.selected_id.clone();
            delegate.rows = rows;
            table.refresh(cx);
            if provider_changed {
                table.clear_selection(cx);
                table.scroll_to_row(0, cx);
            }
            cx.notify();
        });
    }

    fn render_detail(&self, provider: &ProviderRow, cx: &Context<Self>) -> impl IntoElement {
        let state_text = key_state_label(&provider.key_state);
        let state_tag = match provider.key_state {
            KeyState::Accepted => Tag::success(),
            KeyState::Rejected => Tag::danger(),
            KeyState::Unknown => Tag::secondary(),
        }
        .outline()
        .small()
        .rounded(cx.radius_sm())
        .child(div().child(state_text).test_text(state_text));

        let missing = if self.state.read(cx).status() == ConnectionStatus::Offline {
            "Not available offline"
        } else {
            "—"
        };
        let field_value = |value: &Option<String>| {
            value
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(missing)
                .to_owned()
        };
        let endpoint = field_value(&provider.endpoint);
        let masked_key = provider
            .masked_key
            .as_ref()
            .filter(|key| !key.trim().is_empty());
        let credential = match (masked_key, &provider.key_source) {
            (Some(key), Some(source)) => format!("{key} ({source})"),
            (Some(key), None) => key.clone(),
            (None, _) => missing.to_owned(),
        };
        let fingerprint = field_value(&provider.fingerprint);
        let last_checked = field_value(&provider.last_checked);

        let bound_agents_list = if provider.bound_agents.is_empty() {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No bound agents")
                .test_text("No bound agents")
                .into_any_element()
        } else {
            v_flex()
                .id(SharedString::from(format!(
                    "provider-bound-agents-{}",
                    provider.id
                )))
                .test_support()
                .role(Role::List)
                .gap_1()
                .children(provider.bound_agents.iter().map(|(agent, role)| {
                    h_flex()
                        .id(SharedString::from(format!(
                            "provider-bound-agent-{}-{}",
                            provider.id, agent
                        )))
                        .test_support()
                        .role(Role::ListItem)
                        .aria_label(format!("{agent} · {role}"))
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .rounded(cx.radius_sm())
                        .bg(cx.theme().group_box)
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(agent.clone())
                                .test_text(agent.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(role.clone())
                                .test_text(role.clone()),
                        )
                }))
                .into_any_element()
        };

        div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .on_prepaint({
                let view = cx.entity().downgrade();
                move |bounds, window, cx| {
                    // Measure the pane, so dragging its divider also adapts the fields.
                    let narrow = bounds.size.width < rems(46.).to_pixels(window.rem_size());
                    if view.read_with(cx, |this, _| this.detail_narrow != narrow).unwrap_or(false) {
                        window.defer(cx, move |_, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.detail_narrow = narrow;
                                cx.notify();
                            });
                        });
                    }
                }
            })
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .id("provider-detail")
                    .test_support()
                    .role(Role::Group)
                    .aria_label(format!("{} ({})", provider.label, provider.id))
                    .size_full()
                    // Below this height the pane scrolls instead of squeezing the table.
                    .min_h(rems(44.))
                    .min_w_0()
                    .p_4()
                    .gap_4()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_lg()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(provider.label.clone())
                                    .test_text(provider.label.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(provider.id.clone())
                                    .test_text(provider.id.clone()),
                            ),
                    )
                    .child(state_tag),
            )
            .when(provider.key_state == KeyState::Rejected, |this| {
                this.child(
                    div()
                        .id("provider-key-rejected")
                        .flex_shrink_0()
                        .test_support()
                        .test_text("The key was rejected. Replace it in the web dashboard.")
                        .child(Alert::error(
                            "provider-key-rejected-alert",
                            "The key was rejected. Replace it in the web dashboard.",
                        )),
                )
            })
            .child(
                DescriptionList::horizontal()
                    .columns(if self.detail_narrow { 1 } else { 2 })
                    .label_width(rems(8.))
                    .small()
                    .child(
                        DescriptionItem::new("Endpoint").value(
                            div()
                                .child(endpoint.clone())
                                .test_text(endpoint)
                                .into_any_element(),
                        ),
                    )
                    .child(
                        DescriptionItem::new("Credential").value(
                            div()
                                .child(credential.clone())
                                .test_text(credential)
                                .into_any_element(),
                        ),
                    )
                    .child(
                        DescriptionItem::new("Fingerprint").value(
                            div()
                                .when(
                                    provider.fingerprint.as_deref().is_some_and(|value| !value.trim().is_empty()),
                                    |value| value.font_family(cx.theme().mono_font_family.clone()),
                                )
                                .child(fingerprint.clone())
                                .test_text(fingerprint)
                                .into_any_element(),
                        ),
                    )
                    .child(
                        DescriptionItem::new("Last checked").value(
                            div()
                                .child(last_checked.clone())
                                .test_text(last_checked)
                                .into_any_element(),
                        ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .gap_2()
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Models")
                                    .test_text("Models"),
                            )
                            .child(
                                div()
                                    .id("provider-model-filter")
                                    .test_support()
                                    .w(rems(16.))
                                    .child(
                                        Input::new(&self.model_filter)
                                            .small()
                                            .aria_label("Filter models"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("provider-models-table")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .min_w_0()
                            .child(
                                DataTable::new(&self.models)
                                    .accessibility_label("Provider models"),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .flex_shrink_0()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(cx.theme().muted_foreground)
                            .child("Bound agents")
                            .test_text("Bound agents"),
                    )
                    .child(bound_agents_list)
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                "A binding is a policy. It does not prove the agent's last run used this provider.",
                            )
                            .test_text(
                                "A binding is a policy. It does not prove the agent's last run used this provider.",
                            ),
                    ),
            ),
        )
    }
}

impl Render for ProvidersView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = h_flex()
            .w_full()
            .px_4()
            .pt_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("providers-tabs")
                    .underline()
                    .selected_index(match self.tab {
                        ProvidersTab::Providers => 0,
                        ProvidersTab::RoutingMatrix => 1,
                    })
                    .on_click(cx.listener(|this, ix, _, cx| {
                        this.tab = match *ix {
                            1 => ProvidersTab::RoutingMatrix,
                            _ => ProvidersTab::Providers,
                        };
                        cx.notify();
                    }))
                    .child(Tab::new().label("Providers"))
                    .child(Tab::new().label("Routing matrix")),
            );

        let root = v_flex()
            .id("view-providers")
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
                            .font_semibold()
                            .text_color(cx.theme().foreground)
                            .child("Providers")
                            .test_text("Providers"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Keys stay in this account's vault. The app sees a mask and a fingerprint.")
                            .test_text("Keys stay in this account's vault. The app sees a mask and a fingerprint."),
                    )
                    .when(self.state.read(cx).status() == ConnectionStatus::Offline, |header| {
                        header.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Offline · Showing last available data")
                                .test_text("Offline · Showing last available data"),
                        )
                    }),
            )
            .child(header);

        if self.tab == ProvidersTab::RoutingMatrix {
            return root
                .child(
                    div()
                        .id("providers-routing-matrix")
                        .test_support()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .child(
                            Empty::new().header(
                                EmptyHeader::new()
                                    .title(
                                        EmptyTitle::new()
                                            .child("Routing matrix".test_text("Routing matrix")),
                                    )
                                    .description(
                                        EmptyDescription::new().child(
                                            "Routing matrix comes in a later version".test_text(
                                                "Routing matrix comes in a later version",
                                            ),
                                        ),
                                    ),
                            ),
                        ),
                )
                .into_any_element();
        }

        let Some(provider) = self.selected_id.as_ref().and_then(|id| {
            self.state
                .read(cx)
                .providers()
                .iter()
                .find(|provider| provider.id == id.as_ref())
                .cloned()
        }) else {
            return root
                .child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(
                                EmptyTitle::new().child("No providers".test_text("No providers")),
                            )
                            .description(EmptyDescription::new().child(
                                "Providers appear here when the server reports them.".test_text(
                                    "Providers appear here when the server reports them.",
                                ),
                            )),
                    ),
                )
                .into_any_element();
        };

        root.child(
            div().flex_1().min_h_0().min_w_0().child(
                h_resizable("providers-split")
                    .child(
                        resizable_panel()
                            .size(rems(22.).to_pixels(window.rem_size()))
                            .size_range(rems(16.).to_pixels(window.rem_size())..Pixels::MAX)
                            .child(
                                div()
                                    .id("providers-list")
                                    .test_support()
                                    .size_full()
                                    .min_h_0()
                                    .min_w_0()
                                    .child(List::new(&self.list).px_2().py_2()),
                            ),
                    )
                    .child(
                        resizable_panel()
                            .size_range(rems(24.).to_pixels(window.rem_size())..Pixels::MAX)
                            .child(self.render_detail(&provider, cx)),
                    ),
            ),
        )
        .into_any_element()
    }
}
