#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/tooling.rs"]
mod tooling;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, Role, SharedString, TestAppContext, WindowBounds,
    WindowOptions, px, size,
};
use state::{AppState, StateEvent};

fn open_tooling(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
    });
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1440.), px(1100.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| tooling::ToolingView::new(&state, window, cx)),
        )
        .expect("open Tooling")
    });
    (handle, state)
}

#[gpui_kit::test]
fn project_statuses_and_agent_registrations_are_visible(cx: &mut TestAppContext) {
    let (handle, state) = open_tooling(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-tooling").visible());
        assert_eq!(
            window
                .within("project-tools-table")
                .find_all_by_role(Role::Row)
                .iter()
                .filter(|row| row.visible())
                .count(),
            9
        );
        assert_eq!(
            window.find("tooling-project-bedool").label(),
            Some("bedool, Installed, Missing, Installed, Missing")
        );
        assert_eq!(
            window.find("tooling-project-design-kit").label(),
            Some("design-kit, Installed, Missing, Outdated, Missing")
        );
        let mut unregistered = 0;
        for agent in state.read(cx).agent_tooling() {
            let row = window.find(SharedString::from(format!("tooling-agent-{}", agent.agent)));
            assert!(row.visible());
            let status = if agent.registered {
                "Registered"
            } else {
                unregistered += 1;
                "Not registered"
            };
            assert_eq!(
                row.label(),
                Some(format!("{} · {status}", agent.agent).as_str())
            );
        }
        assert_eq!(state.read(cx).agent_tooling().len(), 17);
        assert_eq!(unregistered, 4);
        let painted = texts(window);
        for label in [
            "Missing on 6 projects",
            "Not registered on 4 agents",
            "Offline · Showing last available data",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label),
                "missing {label}"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn state_events_refresh_tables_and_empty_data_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_tooling(cx);
    state.update(cx, AppState::start);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("tooling-project-agent2mind").visible());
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
        assert!(window.try_find("tooling-project-agent2mind").is_none());
        let painted = texts(window);
        for label in ["No project tools", "No agent registrations"] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label)
            );
        }
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("tooling-project-agent2mind").visible());
        assert!(window.find("tooling-agent-kilocode").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn unknown_tools_render_dashes(cx: &mut TestAppContext) {
    let (handle, state) = open_tooling(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        state.apply_document(
            a2m_api::Route::State,
            serde_json::json!({"scan": {"projects": [{"name": "unknown-tools"}]}}),
        );
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("tooling-project-unknown-tools").label(),
            Some("unknown-tools, —, —, —, —")
        );
        assert!(window.find("tooling-project-unknown-tools").visible());
    })
    .unwrap();
}
