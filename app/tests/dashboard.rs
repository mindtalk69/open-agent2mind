#[path = "../src/views/dashboard.rs"]
mod dashboard;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use gpui_kit::base::test_support::texts;
use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, Role, ScrollDelta, SharedString, TestAppContext,
    WindowBounds, WindowOptions, point, rems, size,
};
use state::{AppState, ConnectionStatus, StateEvent};

fn open_dashboard(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    open_dashboard_at_size(cx, 90., 150.)
}
fn open_dashboard_at_size(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(
                        rems(width).to_pixels(cx.theme().font_size),
                        rems(height).to_pixels(cx.theme().font_size),
                    ),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| dashboard::DashboardView::new(&state, window, cx)),
        )
        .expect("open Dashboard")
    });
    (handle, state)
}

#[gpui_kit::test]
fn renders_summary_fleet_notices_and_recent_dispatches(cx: &mut TestAppContext) {
    let (handle, state) = open_dashboard(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-dashboard").visible());
        let painted = texts(window);
        assert!(
            painted
                .iter()
                .any(|text| text.visible() && text.text() == "Dashboard")
        );
        assert!(
            painted
                .iter()
                .any(|text| text.visible() && text.text() == "17 agents on mlk-server")
        );
        for (key, label, value) in [
            ("running", "Running", "3"),
            ("queued", "Queued", "2"),
            ("merged", "Merged today", "14"),
            ("held", "Held at gate", "1"),
            ("reassigned", "Reassigned", "9"),
        ] {
            let id = SharedString::from(format!("dashboard-summary-{key}"));
            assert_eq!(
                window.find(id.clone()).label(),
                Some(format!("{label}: {value}").as_str())
            );
            for expected in [label, value] {
                assert!(painted.iter().any(|text| text.visible()
                    && text.path().contains(&id.clone().into())
                    && text.text() == expected));
            }
        }
        let state = state.read(cx);
        let timeline = window
            .within("dashboard-timeline")
            .find_all_by_role(Role::Row);
        assert_eq!(timeline.len(), state.fleet().len());
        for agent in state.fleet() {
            assert!(
                window
                    .find(SharedString::from(format!("timeline-{}", agent.agent)))
                    .visible()
            );
        }
        let cards = window
            .within("dashboard-attention")
            .find_all_by_role(Role::Article);
        assert_eq!(cards.len(), state.notices().len());
        for notice in state.notices() {
            assert!(
                window
                    .find(SharedString::from(format!("notice-{}", notice.id)))
                    .visible()
            );
            for expected in [
                Some(notice.title.as_str()),
                Some(notice.body.as_str()),
                notice.action.as_ref().map(|action| action.label.as_str()),
            ]
            .into_iter()
            .flatten()
            {
                assert!(
                    painted
                        .iter()
                        .any(|text| text.visible() && text.text() == expected)
                );
            }
        }
        let rows = window
            .within("dashboard-recent")
            .find_all_by_role(Role::Row);
        assert_eq!(
            window
                .within("dashboard-recent")
                .find_by_label("Dispatch work")
                .role(),
            Some(Role::ColumnHeader)
        );
        assert!(
            painted
                .iter()
                .any(|text| text.visible() && text.text() == "Work")
        );
        assert_eq!(rows.iter().filter(|row| row.label().is_some()).count(), 5);
        for dispatch in state.recent_dispatches() {
            let row = window.find(SharedString::from(format!(
                "dispatch-{}-{}",
                dispatch.at, dispatch.agent
            )));
            assert!(row.visible());
            let result = match dispatch.result {
                state::DispatchResult::Running => "Running",
                state::DispatchResult::Merged => "Merged",
                state::DispatchResult::Review => "Review",
                state::DispatchResult::Held => "Held",
                state::DispatchResult::Failed => "Failed",
                state::DispatchResult::Queued => "Queued",
            };
            let label = row.label().expect("accessible dispatch cells");
            assert!(label.ends_with(result));
            let bar = window.find(SharedString::from(format!(
                "timeline-dispatch-{}-{}",
                dispatch.at, dispatch.agent
            )));
            assert!(bar.visible());
            assert_eq!(
                bar.label(),
                Some(format!("{}: {result}", dispatch.work).as_str())
            );
            for expected in [
                &dispatch.at,
                &dispatch.agent,
                &dispatch.lane,
                &dispatch.work,
            ] {
                assert!(label.contains(expected));
            }
        }
        assert_eq!(state.summary().merged_today, Some(14));
        assert_eq!(state.summary().reassigned, Some(9));
    })
    .unwrap();
}

#[gpui_kit::test]
fn compact_window_scrolls_to_recent_dispatches(cx: &mut TestAppContext) {
    let (handle, _) = open_dashboard_at_size(cx, 60., 40.);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("dashboard-summary").visible());
        assert!(!window.find("dispatch-2026-12-06T10:39:00Z-muse").visible());
        let distance = rems(200.).to_pixels(window.rem_size());
        window.scroll(
            "view-dashboard",
            ScrollDelta::Pixels(point(Default::default(), -distance)),
            cx,
        );
        assert!(window.find("view-dashboard").visible());
        assert!(window.find("dispatch-2026-12-06T10:39:00Z-muse").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn map_switch_and_keyboard_return_preserve_data(cx: &mut TestAppContext) {
    let (handle, state) = open_dashboard(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.within("dashboard-pulse-tabs").click(1usize, cx);
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "Map comes in a later version")
        );
        assert!(window.try_find("dashboard-timeline").is_none());
    })
    .unwrap();
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "Map comes in a later version")
        );
        window.press("left", cx);
        window.press("enter", cx);
        assert!(window.find("dashboard-timeline").visible());
        assert_eq!(
            window
                .within("dashboard-timeline")
                .find_all_by_role(Role::Row)
                .len(),
            state.read(cx).fleet().len()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn changed_state_shows_empty_content_then_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_dashboard(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for expected in [
            "0 agents on —",
            "No agents",
            "No notices",
            "No recent dispatches",
            "Offline · Showing last available data",
        ] {
            assert!(
                texts(window)
                    .iter()
                    .any(|text| text.visible() && text.text() == expected),
                "missing {expected}"
            );
        }
        assert!(
            window
                .within("dashboard-recent")
                .find_all_by_role(Role::Row)
                .is_empty()
        );
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("dashboard-summary-running").label(),
            Some("Running: 3")
        );
        assert_eq!(
            window
                .within("dashboard-timeline")
                .find_all_by_role(Role::Row)
                .len(),
            state.read(cx).fleet().len()
        );
        assert!(window.find("dispatch-2026-12-06T10:59:00Z-codex").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn live_built_summary_renders_missing_counters_as_dashes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(|cx| AppState::disconnected("localhost".into(), cx));
    state.update(cx, |state, cx| {
        state.connect(
            a2m_client::Config {
                base_url: "http://127.0.0.1:1".into(),
                token: None,
            },
            cx,
        )
    });
    state.read_with(cx, |state, _| {
        assert_eq!(state.summary().merged_today, None);
        assert_eq!(state.summary().reassigned, None);
    });
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| dashboard::DashboardView::new(&state, window, cx))
        })
        .expect("open Dashboard")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = texts(window);
        for (key, label) in [("merged", "Merged today"), ("reassigned", "Reassigned")] {
            let id = SharedString::from(format!("dashboard-summary-{key}"));
            assert_eq!(
                window.find(id.clone()).label(),
                Some(format!("{label}: —").as_str())
            );
            assert!(painted.iter().any(|text| text.visible()
                && text.path().contains(&id.clone().into())
                && text.text() == "—"));
        }
        assert_eq!(state.read(cx).summary().merged_today, None);
        assert_eq!(state.read(cx).summary().reassigned, None);
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_fleet_timeline_loads_with_a_skeleton_until_the_state_document(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(|cx| AppState::disconnected("mlk-server".into(), cx));
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| dashboard::DashboardView::new(&state, window, cx))
        })
        .expect("open Dashboard")
    });

    // While the first /api/state is pending, the timeline shows the skeleton
    // instead of the "No agents" empty state.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let loading = window.find("dashboard-loading");
        assert!(loading.visible());
        assert_eq!(loading.label(), Some("Loading dashboard"));
        assert!(
            !texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No agents")
        );
    })
    .expect("loading skeleton replaces the empty fleet timeline");

    // When not loading, the existing empty state is unchanged.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Offline));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("dashboard-loading").is_none());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No agents")
        );
    })
    .expect("empty fleet timeline is unchanged when not loading");
}
