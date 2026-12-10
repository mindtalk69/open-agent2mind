#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/views/mod.rs"]
mod views;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, SharedString, TestAppContext};
use state::{AppState, ConnectionStatus, StateEvent};

fn open_shell(
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<AppState>, Entity<views::Shell>) {
    cx.update(gpui_kit::init);
    cx.update(views::bind_keys);
    let state = cx.new(AppState::sample);
    // Use the same bootstrap helper as main.rs so Root ownership is exercised too.
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open shell")
    });
    (handle, state, shell)
}

#[gpui_kit::test]
fn all_eleven_destinations_are_reachable(cx: &mut TestAppContext) {
    let (handle, _, _) = open_shell(cx);
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    // Exercise every action through the Shell's real platform key bindings.
    let destinations = [
        ("1", "view-dashboard"),
        ("2", "view-fleet"),
        ("3", "view-providers"),
        ("4", "view-projects"),
        ("5", "view-tooling"),
        ("6", "view-architecture"),
        ("7", "view-runs"),
        ("8", "view-plans"),
        ("9", "view-assessments"),
        ("0", "view-coordination"),
        (",", "view-settings"),
    ];
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-dashboard").visible());
        // Start elsewhere so even ShowDashboard must replace a previous destination.
        window.press(&format!("{modifier}-0"), cx);
        assert!(window.find("view-coordination").visible());
        for (key, destination) in &destinations {
            window.press(&format!("{modifier}-{key}"), cx);
            assert!(window.find(*destination).visible());
            for (_, other) in destinations
                .iter()
                .filter(|(_, other)| other != destination)
            {
                assert!(
                    window.try_find(*other).is_none(),
                    "{other} is still mounted"
                );
            }
        }
    })
    .expect("navigate all eleven destinations");
}

#[gpui_kit::test]
fn selecting_a_run_changes_the_log(cx: &mut TestAppContext) {
    let (handle, state, _) = open_shell(cx);
    let ids: Vec<SharedString> = state.read_with(cx, |state, _| {
        state
            .runs()
            .iter()
            .map(|run| run.id.clone().into())
            .collect()
    });
    assert!(ids.len() >= 2, "sample must contain a second run");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-runs", cx);
        assert!(window.find("view-runs").visible());
        assert_eq!(
            window.find("run-log").label(),
            Some(format!("Log for {}", ids[0]).as_str())
        );
        window.click(ids[1].clone(), cx);
    })
    .expect("select the second run");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(ids[0].clone()).selected(), Some(false));
        assert_eq!(window.find(ids[1].clone()).selected(), Some(true));
        assert!(window.find("run-log").visible());
        assert_eq!(
            window.find("run-log").label(),
            Some(format!("Log for {}", ids[1]).as_str())
        );
    })
    .expect("log follows the selected run");
}

#[gpui_kit::test]
fn selection_survives_a_state_change(cx: &mut TestAppContext) {
    let (handle, state, _) = open_shell(cx);
    // Non-default rows make an accidental reset to the first row observable.
    let (plan_id, assessment_id) = state.read_with(cx, |state, _| {
        (
            state.plans()[1].id.clone(),
            state.assessments()[1].id.clone(),
        )
    });
    let assessment_row = format!("assessment-row-{assessment_id}");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-plans", cx);
        window.click(plan_id.clone(), cx);
    })
    .expect("select a plan through the Shell");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(plan_id.clone()).selected(), Some(true));
        assert!(
            window
                .find("plan-detail")
                .label()
                .unwrap()
                .contains(&plan_id)
        );
        window.click("nav-assessments", cx);
        window.click(assessment_row.clone(), cx);
    })
    .expect("select an assessment through the Shell");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(assessment_row.clone()).selected(), Some(true));
        assert!(
            window
                .find("assessment-detail")
                .label()
                .unwrap()
                .contains(&assessment_id)
        );
    })
    .expect("assessment selection updates its detail");

    state.update(cx, |_, cx| {
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(assessment_row.clone()).selected(), Some(true));
        assert!(
            window
                .find("assessment-detail")
                .label()
                .unwrap()
                .contains(&assessment_id)
        );
        window.click("nav-plans", cx);
        assert_eq!(window.find(plan_id.clone()).selected(), Some(true));
        assert!(window.find("plan-detail").visible());
        assert!(
            window
                .find("plan-detail")
                .label()
                .unwrap()
                .contains(&plan_id)
        );
        window.click("nav-assessments", cx);
        assert_eq!(window.find(assessment_row).selected(), Some(true));
        assert!(window.find("assessment-detail").visible());
        assert!(
            window
                .find("assessment-detail")
                .label()
                .unwrap()
                .contains(&assessment_id)
        );
    })
    .expect("both selections survive the update and navigation");
}

#[gpui_kit::test]
fn offline_keeps_the_data_on_screen(cx: &mut TestAppContext) {
    let (handle, state, _) = open_shell(cx);
    let ids: Vec<SharedString> = state.read_with(cx, |state, _| {
        state
            .runs()
            .iter()
            .map(|run| run.id.clone().into())
            .collect()
    });
    assert!(!ids.is_empty(), "sample must contain runs");
    let before = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("nav-runs", cx);
            assert!(window.find("runs-table").visible());
            ids.iter()
                .map(|id| {
                    let row = window.find(id.clone());
                    assert!(row.visible());
                    row.label()
                        .expect("run row has accessible cell values")
                        .to_owned()
                })
                .collect::<Vec<_>>()
        })
        .expect("read runs before reporting Offline");

    // The public offline feed API is start(); sample data already starts Offline.
    state.update(cx, AppState::start);
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |state, _| state.status()),
        ConnectionStatus::Offline
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-runs").visible());
        assert!(window.find("runs-table").visible());
        for (id, label) in ids.iter().zip(&before) {
            let row = window.find(id.clone());
            assert!(row.visible());
            assert_eq!(row.label(), Some(label.as_str()));
        }
        // Shell exposes the displayed status string as the status bar's aria label.
        let status = window.find("connection-status");
        assert!(status.visible());
        assert!(status.label().unwrap().contains("Offline"));
    })
    .expect("Offline keeps the last runs visible with status text");
}

#[gpui_kit::test]
fn window_sits_under_root(cx: &mut TestAppContext) {
    let (handle, _, shell) = open_shell(cx);
    cx.update_window(handle, |root, window, cx| {
        let root = root
            .downcast::<Root>()
            .expect("window root must be gpui-kit Root");
        let content = root
            .read(cx)
            .view()
            .clone()
            .downcast::<views::Shell>()
            .expect("Root must contain the application Shell");
        assert_eq!(content.entity_id(), shell.entity_id());
        window.render_frame(cx);
        assert!(window.find("view-dashboard").visible());
    })
    .expect("verify bootstrap Root and Shell ownership");
}

#[gpui_kit::test]
fn status_bar_shows_data_loading_only_while_the_state_document_is_pending(cx: &mut TestAppContext) {
    let (handle, state, _) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("data-loading").is_none());
    })
    .expect("sample state is not loading");

    // The reported scenario: the status says Live but the first /api/state
    // document has not been applied yet.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let loading = window.find("data-loading");
        assert!(loading.visible());
        assert_eq!(loading.label(), Some("Loading data"));
    })
    .expect("loading indicator appears while the first state is pending");

    // Offline ends the wait and hides the indicator again.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Offline));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("data-loading").is_none());
    })
    .expect("loading indicator disappears when the feed stops");
}
