use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, IndexPath,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, CoordinationEntry, StateEvent};

struct CoordinationList {
    rows: Vec<CoordinationEntry>,
}

impl CoordinationList {
    fn rows(state: &AppState) -> Vec<CoordinationEntry> {
        let mut rows = state.coordination().to_vec();
        // The offline feed supplies ISO timestamps in UTC.
        rows.sort_by(|left, right| right.at.cmp(&left.at));
        rows
    }
}

impl ListDelegate for CoordinationList {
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
        let entry = self.rows.get(ix.row)?;
        Some(
            ListItem::new(SharedString::from(entry.id.clone()))
                .accessibility_label(format!("{} · {}", entry.at, entry.summary))
                .py_2()
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(entry.at.clone())
                                .test_text(entry.at.clone()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .truncate()
                                .child(entry.summary.clone())
                                .test_text(entry.summary.clone()),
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

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        let title = "No coordination events";
        let description = "Handoffs between Claude, Hermes and JEV appear here.";
        Empty::new().header(
            EmptyHeader::new()
                .title(EmptyTitle::new().child(title.test_text(title)))
                .description(EmptyDescription::new().child(description.test_text(description))),
        )
    }
}

pub struct CoordinationView {
    state: Entity<AppState>,
    list: Entity<ListState<CoordinationList>>,
    selected_id: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

impl CoordinationView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = CoordinationList::rows(state.read(cx));
        let list = cx.new(|cx| ListState::new(CoordinationList { rows }, window, cx));
        let selection_subscription = cx.subscribe(&list, |this, list, _: &ListEvent, cx| {
            let list = list.read(cx);
            this.selected_id = list
                .selected_index()
                .and_then(|ix| list.delegate().rows.get(ix.row))
                .map(|entry| entry.id.clone().into());
            cx.notify();
        });
        let state_subscription =
            cx.subscribe_in(state, window, |this, _, _: &StateEvent, window, cx| {
                let rows = CoordinationList::rows(this.state.read(cx));
                let selected = this.selected_id.as_ref().and_then(|id| {
                    rows.iter()
                        .position(|entry| entry.id == id.as_ref())
                        .map(IndexPath::new)
                });
                if selected.is_none() {
                    this.selected_id = None;
                }
                this.list.update(cx, |list, cx| {
                    list.delegate_mut().rows = rows;
                    list.set_selected_index(selected, window, cx);
                    cx.notify();
                });
                cx.notify();
            });
        Self {
            state: state.clone(),
            list,
            selected_id: None,
            _subscriptions: [selection_subscription, state_subscription],
        }
    }
}

impl Render for CoordinationView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("view-coordination")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .id("coordination-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(List::new(&self.list).px_4().py_2()),
            )
    }
}
