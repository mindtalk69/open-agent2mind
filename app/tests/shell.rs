#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/views/mod.rs"]
mod views;

use a2m_model::{Applied, live_rows, plan_rows};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};

fn open_shell(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<state::AppState>) {
    cx.update(gpui_kit::init);
    cx.update(views::bind_keys);
    let state = cx.new(state::AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open shell")
    });
    (handle, state)
}

#[test]
fn samples_parse() {
    let mut live = sample::live().expect("live samples parse");
    assert!(!live_rows(&live).is_empty());
    // The supplied patch predates the initial SSE snapshot and must stay ignored.
    let patch = serde_json::from_str(include_str!(
        "../../crates/a2m-api/tests/fixtures/patch.json"
    ))
    .expect("patch parses");
    assert_eq!(live.apply(&patch), Applied::Ignored);
    assert_eq!(live.seq(), 4);
    let fleet = sample::fleet().expect("fleet parses");
    assert_eq!(fleet.len(), 8);
    assert_eq!(
        fleet
            .iter()
            .map(|row| row.agent.as_str())
            .collect::<Vec<_>>(),
        [
            "codex",
            "agy",
            "dsh",
            "pi",
            "opencode",
            "codebuddy",
            "copilot",
            "omp"
        ]
    );
    let plans = sample::plans().expect("plans parse");
    assert_eq!(plan_rows(&plans).len(), 3);
    assert!(
        plans
            .plans
            .iter()
            .all(|plan| (2..=4).contains(&plan.tasks.len()))
    );
    assert_eq!(views::live::elapsed(live_rows(&live)[0]), "5m 00s");
}

#[gpui_kit::test]
fn sidebar_switches_views(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-runs").visible());
        for id in [
            "nav-runs",
            "nav-fleet",
            "nav-plans",
            "nav-assessments",
            "nav-coordination",
        ] {
            assert!(window.find(id).visible());
        }
        assert!(window.try_find("view-fleet").is_none());
        window.click("nav-fleet", cx);
        assert!(window.find("view-fleet").visible());
        assert!(window.find("fleet-table").visible());
        assert!(window.try_find("view-runs").is_none());
        window.click("nav-plans", cx);
        assert!(window.find("view-plans").visible());
        assert!(window.try_find("view-fleet").is_none());
        window.click("plan-row-1", cx);
        assert_eq!(
            window.find("plan-detail").label(),
            Some("sample-delivery · Executing · revision 2")
        );
        window.click("nav-assessments", cx);
        assert!(window.find("view-assessments").visible());
        assert!(window.try_find("view-plans").is_none());
        window.click("nav-coordination", cx);
        assert!(window.find("view-coordination").visible());
        assert!(window.try_find("view-assessments").is_none());
        window.click("nav-runs", cx);
        assert!(window.find("view-runs").visible());
        assert!(window.try_find("view-coordination").is_none());
    })
    .expect("interact with shell");
}

#[gpui_kit::test]
fn keyboard_switches_views(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx);
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (key, id) in [
            (3, "view-plans"),
            (4, "view-assessments"),
            (5, "view-coordination"),
            (2, "view-fleet"),
            (1, "view-runs"),
        ] {
            window.press(&format!("{modifier}-{key}"), cx);
            assert!(window.find(id).visible());
        }
        // Keep shell shortcuts working after a child control takes focus.
        window.click("nav-plans", cx);
        window.click("plan-row-1", cx);
        window.press(&format!("{modifier}-4"), cx);
        assert!(window.find("view-assessments").visible());
        window.press(&format!("{modifier}-1"), cx);
        assert!(window.find("view-runs").visible());
    })
    .expect("use destination shortcuts");
}

#[gpui_kit::test]
fn status_bar_uses_app_state(cx: &mut TestAppContext) {
    let (handle, state) = open_shell(cx);
    let count = state.read_with(cx, |state, _| state.runs().len());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("connection-status").label(), Some("Offline"));
        assert_eq!(
            window.find("run-count").label(),
            Some(format!("{count} runs").as_str())
        );
        assert_eq!(window.find("sequence").label(), Some("seq 4"));
        assert!(
            window
                .find("last-updated")
                .label()
                .unwrap()
                .starts_with("updated ")
        );
    })
    .expect("read sample status");

    state.update(cx, |state, cx| {
        *state = state::AppState::default();
        cx.emit(state::StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("run-count").label(), Some("0 runs"));
        assert_eq!(window.find("sequence").label(), Some("seq 0"));
        assert!(window.try_find("last-updated").is_none());
        window.click("nav-assessments", cx);
        assert!(window.find("view-assessments").visible());
        window.click("nav-coordination", cx);
        assert!(window.find("view-coordination").visible());
    })
    .expect("refresh after state changes");
}

#[gpui_kit::test]
fn sidebar_collapses_and_keeps_navigation(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let expanded_width = window.find("nav-runs").bounds().size.width;
        window.click("collapse", cx);
        assert!(window.find("nav-runs").bounds().size.width < expanded_width);
        window.click("nav-coordination", cx);
        assert!(window.find("view-coordination").visible());
        window.click("collapse", cx);
        assert_eq!(window.find("nav-runs").bounds().size.width, expanded_width);
    })
    .expect("toggle sidebar");
}
