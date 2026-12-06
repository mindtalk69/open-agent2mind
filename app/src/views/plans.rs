use a2m_api::PlansResponse;
use a2m_model::{PlanRow, plan_rows};
use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{ActiveTheme, button::Button, h_flex, v_flex};
use gpui_kit::{prelude::*, *};

use crate::sample;

pub struct PlansView {
    response: PlansResponse,
    rows: Vec<PlanRow>,
    selected: usize,
}

impl PlansView {
    pub fn new() -> Self {
        let response = sample::plans().expect("embedded plan sample must parse");
        Self {
            rows: plan_rows(&response),
            response,
            selected: 0,
        }
    }
}

impl Render for PlansView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = &self.rows[self.selected];
        let plan = self
            .response
            .plans
            .iter()
            .find(|plan| plan.id == selected.id)
            .expect("plan rows come from the sample response");
        let detail_label = format!(
            "{} · {} · revision {}",
            selected.id, selected.state_label, selected.revision
        );
        let detail = v_flex()
            .id("plan-detail")
            .test_support()
            .role(Role::Group)
            .aria_label(detail_label.clone())
            .flex_1()
            .min_w_0()
            .gap_3()
            .p_4()
            .child(detail_label)
            .child(plan.objective.clone().unwrap_or_default())
            .child("Tasks · id / state / agent")
            .children(plan.tasks.iter().map(|task| {
                div().child(format!(
                    "{} · {} · {}",
                    task.id,
                    task.state,
                    task.agent.as_deref().unwrap_or("—")
                ))
            }));

        v_flex()
            .id("view-plans")
            .test_support()
            .size_full()
            .p_4()
            .gap_3()
            .child("Plans")
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(
                        v_flex()
                            .w(px(340.))
                            .gap_2()
                            .children(self.rows.iter().enumerate().map(|(ix, row)| {
                                Button::new(SharedString::from(format!("plan-row-{ix}")))
                                    .label(format!("{} · {}", row.id, row.state_label))
                                    .w_full()
                                    .when(self.selected == ix, |button| {
                                        button.bg(cx.theme().accent)
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected = ix;
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(detail),
            )
    }
}
