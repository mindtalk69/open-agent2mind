use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, StateEvent};

pub struct AssessmentsView {
    state: Entity<AppState>,
    _subscription: Subscription,
}

impl AssessmentsView {
    pub fn new(state: &Entity<AppState>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            state: state.clone(),
            _subscription: cx.subscribe(state, |_, _, _: &StateEvent, cx| cx.notify()),
        }
    }
}

impl Render for AssessmentsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.read(cx).assessments();
        v_flex()
            .id("view-assessments")
            .test_support()
            .size_full()
            .p_4()
            .gap_2()
            .when(rows.is_empty(), |view| {
                view.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child("No assessments yet"),
                )
            })
            .children(rows.iter().map(|row| {
                div()
                    .id(SharedString::from(row.id.clone()))
                    .child(format!("{} · {}", row.id, row.state))
            }))
    }
}
