#[path = "../src/views/providers.rs"]
mod providers;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext, Entity, ScrollDelta, SharedString, TestAppContext, point,
};
use state::{AppState, StateEvent};

fn open_providers(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| providers::ProvidersView::new(&state, window, cx))
        })
        .expect("open Providers")
    });
    (handle, state)
}

#[gpui_kit::test]
fn lists_11_providers_and_selects_first_with_12_models_and_bound_agents(cx: &mut TestAppContext) {
    let (handle, state) = open_providers(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-providers").visible());
        assert!(window.find("providers-list").visible());
        assert!(window.find("provider-detail").visible());
        let painted = texts(window);
        for expected in [
            "Providers",
            "Keys stay in this account's vault. The app sees a mask and a fingerprint.",
            "Offline · Showing last available data",
        ] {
            assert!(painted.iter().any(|text| text.visible() && text.text() == expected));
        }
        assert_eq!(
            painted
                .iter()
                .filter(|text| text.visible()
                    && text.text() == "Not available offline"
                    && text.path().contains(&"provider-detail".into()))
                .count(),
            4
        );

        let all_providers = state.read(cx).providers();
        assert_eq!(all_providers.len(), 11);
        for provider in all_providers {
            assert!(
                window.find(SharedString::from(provider.id.clone())).visible(),
                "expected provider {} to be visible",
                provider.id
            );
        }

        // First provider (azure-openai) is selected by default and shows 12 models.
        assert_eq!(
            window.find("provider-detail").label(),
            Some("Azure OpenAI (azure-openai)")
        );
        for i in 1..=4 {
            assert!(
                window
                    .find(SharedString::from(format!(
                        "provider-model-azure-openai-sample-deployment-{i}"
                    )))
                    .visible(),
                "expected sample-deployment-{i} to be visible"
            );
        }
        let painted = texts(window);
        assert!(
            painted
                .iter()
                .any(|t| t.visible() && t.text() == "goose · default")
        );
        window.scroll(
            "provider-models-table",
            ScrollDelta::Lines(point(0., -20.)),
            cx,
        );
        window.render_frame(cx);
        assert!(
            window
                .find("provider-model-azure-openai-sample-deployment-12")
                .visible(),
            "expected sample-deployment-12 after scrolling"
        );
        assert!(
            window
                .find("provider-model-azure-openai-sample-deployment-12")
                .bounds()
                .bottom()
                <= window.find("provider-models-table").bounds().bottom(),
            "the final model row must fit entirely inside its scroll area"
        );

        // Bound agents and policy note are shown.
        assert!(
            window
                .find("provider-bound-agent-azure-openai-goose")
                .visible()
        );
        let painted = texts(window);
        assert!(painted.iter().any(|t| {
            t.visible()
                && t.text()
                    == "A binding is a policy. It does not prove the agent's last run used this provider."
        }));
    })
    .unwrap();
}

#[gpui_kit::test]
fn selecting_openai_shows_rejected_alert_and_hides_azure_models(cx: &mut TestAppContext) {
    let (handle, _) = open_providers(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("openai", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("provider-detail").label(),
            Some("OpenAI (openai)")
        );
        assert!(window.find("provider-key-rejected").visible());
        let painted = texts(window);
        assert!(painted.iter().any(|t| {
            t.visible() && t.text() == "The key was rejected. Replace it in the web dashboard."
        }));
        assert!(
            window
                .try_find("provider-model-azure-openai-sample-deployment-1")
                .is_none()
        );
        assert!(window.find("provider-model-openai-sample-openai").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn model_filter_narrows_models_and_routing_matrix_tab_shows_later_version(cx: &mut TestAppContext) {
    let (handle, _) = open_providers(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Filter models").visible());
        window.click("provider-model-filter", cx);
        window.input("deployment-12", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("provider-model-azure-openai-sample-deployment-12")
                .visible()
        );
        assert!(
            window
                .try_find("provider-model-azure-openai-sample-deployment-2")
                .is_none()
        );

        // Switch to Routing matrix tab.
        window.within("providers-tabs").click(1usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("providers-routing-matrix").visible());
        let painted = texts(window);
        assert!(
            painted
                .iter()
                .any(|t| { t.visible() && t.text() == "Routing matrix comes in a later version" })
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn selection_survives_state_change_and_empty_state_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_providers(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("openai", cx);
    })
    .unwrap();
    cx.run_until_parked();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("provider-detail").label(),
            Some("OpenAI (openai)")
        );
    })
    .unwrap();

    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("provider-detail").label(),
            Some("OpenAI (openai)")
        );
    })
    .unwrap();

    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = texts(window);
        assert!(
            painted
                .iter()
                .any(|t| t.visible() && t.text() == "No providers")
        );
        assert!(window.try_find("providers-list").is_none());
        assert!(window.try_find("provider-detail").is_none());
    })
    .unwrap();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("provider-detail").label(),
            Some("Azure OpenAI (azure-openai)")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn models_table_keeps_height_at_minimum_window_size(cx: &mut TestAppContext) {
    let (handle, _) = open_providers(cx);
    // Shell chrome takes part of the 800x600 minimum window; the view gets less.
    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(560.), gpui_kit::px(520.)),
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let table = window.find("provider-models-table").bounds();
        assert!(
            table.size.height >= gpui_kit::px(100.),
            "models table collapsed to {:?}",
            table.size.height
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn provider_fields_stack_without_wrapping_in_a_narrow_pane(cx: &mut TestAppContext) {
    let (handle, _) = open_providers(cx);
    for (width, stacked) in [(1600., false), (740., true), (1600., false)] {
        // An 800-wide shell leaves roughly 740 for the view after icon navigation.
        cx.simulate_window_resize(
            handle,
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(520.)),
        );
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let values: Vec<_> = texts(window)
                .into_iter()
                .filter(|text| text.text() == "Not available offline")
                .collect();
            assert_eq!(values.len(), 4);
            for value in &values {
                assert!(value.visible());
                assert!(
                    value.bounds().size.height <= gpui_kit::rems(2.).to_pixels(window.rem_size()),
                    "value wrapped: {:?}",
                    value.bounds()
                );
                assert!(value.bounds().right() <= window.find("provider-detail").bounds().right());
            }
            if stacked {
                for pair in values.windows(2) {
                    assert_eq!(pair[0].bounds().left(), pair[1].bounds().left());
                    assert!(pair[0].bounds().bottom() <= pair[1].bounds().top());
                }
            } else {
                assert_eq!(values[0].bounds().top(), values[1].bounds().top());
                assert!(values[0].bounds().right() <= values[1].bounds().left());
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn live_role_binding_is_visible_in_provider_detail(cx: &mut TestAppContext) {
    let (handle, state) = open_providers(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        state.apply_document(a2m_api::Route::Roles, serde_json::json!({"roles": {"reviewer": {"provider": "live-provider"}}}));
        state.apply_document(a2m_api::Route::State, serde_json::json!({"scan": {}, "providers": {"providers": [{"id": "live-provider", "label": "Live Provider"}]}}));
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find("provider-bound-agent-live-provider-reviewer")
                .label(),
            Some("reviewer · Role")
        );
        assert_eq!(
            window.find("provider-detail").label(),
            Some("Live Provider (live-provider)")
        );
    })
    .unwrap();
}
