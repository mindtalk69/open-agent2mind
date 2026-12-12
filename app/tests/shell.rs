#[path = "../src/geo_model.rs"]
mod geo_model;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/mod.rs"]
mod views;

use a2m_model::{Applied, live_rows, plan_rows};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, rems};

fn open_shell(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<state::AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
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
    assert_eq!(fleet.len(), 17);
    assert_eq!(
        fleet
            .iter()
            .take(8)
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
        assert!(window.find("view-dashboard").visible());
        for id in [
            "nav-dashboard",
            "nav-fleet",
            "nav-providers",
            "nav-projects",
            "nav-tooling",
            "nav-architecture",
            "nav-geo",
            "nav-runs",
            "nav-plans",
            "nav-assessments",
            "nav-coordination",
            "nav-settings",
        ] {
            assert!(window.find(id).visible());
        }
        assert!(window.try_find("view-fleet").is_none());
        assert!(window.find_by_label("Work").visible());
        let mut previous = None;
        for name in [
            "dashboard",
            "fleet",
            "providers",
            "projects",
            "tooling",
            "architecture",
            "geo",
            "runs",
            "plans",
            "assessments",
            "coordination",
            "settings",
        ] {
            let nav = format!("nav-{name}");
            let bounds = window.find(nav.clone()).bounds();
            if let Some(bottom) = previous {
                assert!(bounds.top() >= bottom, "{nav} is out of order");
            }
            previous = Some(bounds.bottom());
            window.click(nav.clone(), cx);
            assert!(window.find(format!("view-{name}")).visible());
            assert_eq!(
                window.within(nav).find("sidebar-item").selected(),
                Some(true)
            );
        }
        window.click("nav-dashboard", cx);
        window.click("nav-fleet", cx);
        assert!(window.find("view-fleet").visible());
        assert!(window.find("fleet-table").visible());
        assert!(window.try_find("view-runs").is_none());
        window.click("nav-plans", cx);
        assert!(window.find("view-plans").visible());
        assert!(window.try_find("view-fleet").is_none());
        assert!(window.find("plans-table").visible());
        assert!(window.find("plan-detail").visible());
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
            ("8", "view-plans"),
            ("9", "view-assessments"),
            ("0", "view-coordination"),
            ("2", "view-fleet"),
            ("7", "view-runs"),
            (",", "view-settings"),
            ("1", "view-dashboard"),
        ] {
            window.press(&format!("{modifier}-{key}"), cx);
            assert!(window.find(id).visible());
        }
        // Keep shell shortcuts working after a child control takes focus.
        window.click("nav-plans", cx);
        window.click("plans-table", cx);
        window.press(&format!("{modifier}-9"), cx);
        assert!(window.find("view-assessments").visible());
        window.press(&format!("{modifier}-7"), cx);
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

#[gpui_kit::test]
fn sidebar_resize_crossings_override_manual_choice(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx);
    let expanded = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("nav-runs").bounds().size.width
        })
        .unwrap();
    for (width, manual_toggle, collapsed) in [
        (800., false, true),
        (800., true, false),
        (850., false, false),
        (1099., false, false),
        (1100., false, false),
        (1100., true, true),
        (1200., false, true),
        (1099., false, true),
        (1100., false, false),
    ] {
        cx.simulate_window_resize(
            handle,
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(600.)),
        );
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            if manual_toggle {
                window.click("collapse", cx);
            }
            assert_eq!(
                window.find("nav-runs").bounds().size.width < expanded,
                collapsed
            );
            for (id, label) in [
                ("nav-runs", "Runs"),
                ("nav-providers", "Providers"),
                ("nav-settings", "Settings"),
            ] {
                assert_eq!(window.within(id).find("sidebar-item").label(), Some(label));
            }
            window.click("nav-runs", cx);
            assert!(window.find("runs-table").visible());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn shell_counts_and_drift_follow_state(cx: &mut TestAppContext) {
    let (handle, state) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("title-bar").bounds().size.height,
            rems(2.5).to_pixels(window.rem_size())
        );
        for (id, count) in [
            ("nav-fleet-count", "17"),
            ("nav-providers-count", "11"),
            ("nav-projects-count", "17"),
        ] {
            assert!(window.find(id).visible());
            assert_eq!(window.find(id).label(), Some(count));
        }
        assert_eq!(
            window.find("title-drift").label(),
            Some("Drift on 2 agents")
        );
        assert!(window.find("title-drift").visible());
        let search = window.find("shell-search").bounds();
        let drift = window.find("title-drift").bounds();
        assert!(drift.left() >= search.right());
        window.click("title-drift", cx);
        assert!(window.find("view-fleet").visible());
        window.click("collapse", cx);
        assert!(window.try_find("nav-fleet-count").is_none());
        window.click("collapse", cx);
        assert!(window.find("nav-fleet-count").visible());
    })
    .expect("inspect counts and navigate from drift warning");

    state.update(cx, |state, cx| {
        *state = state::AppState::default();
        cx.emit(state::StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("title-drift").is_none());
        for id in [
            "nav-fleet-count",
            "nav-providers-count",
            "nav-projects-count",
        ] {
            assert_eq!(window.find(id).label(), Some("0"));
        }
    })
    .expect("clear drift warning and refresh counts for empty state");
}

#[gpui_kit::test]
fn shell_chrome_is_readonly_and_uses_real_status(cx: &mut TestAppContext) {
    let (handle, state) = open_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("agent2mind").visible());
        assert_eq!(
            window.find("connection-card").label(),
            Some("mlk-server: Offline")
        );
        assert_eq!(
            window.find("app-version").label(),
            Some(concat!("v", env!("CARGO_PKG_VERSION")))
        );
        let search = window.find("shell-search");
        assert_eq!(search.label(), Some("Search agents, projects and commands"));
        // Kit 0.12's editor snapshot omits the disabled flag; prove that the
        // disabled field rejects focus and typing through real input instead.
        assert_eq!(search.focused(), Some(false));
        assert_eq!(search.value(), Some(""));
        window.click("shell-search", cx);
        assert_eq!(window.find("shell-search").focused(), Some(false));
        window.input("should not change", cx);
        assert_eq!(window.find("shell-search").value(), Some(""));
        assert!(window.find("view-dashboard").visible());
        for (id, name) in [
            ("coordinator-claude", "Claude"),
            ("coordinator-hermes", "Hermes"),
            ("coordinator-jev", "JEV"),
        ] {
            assert_eq!(
                window.find(id).label(),
                Some(format!("{name}: No data").as_str())
            );
        }
    })
    .expect("inspect readonly shell chrome");
    state.update(cx, |state, cx| {
        *state = state::AppState::default();
        cx.emit(state::StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (id, name) in [
            ("coordinator-claude", "Claude"),
            ("coordinator-hermes", "Hermes"),
            ("coordinator-jev", "JEV"),
        ] {
            assert_eq!(
                window.find(id).label(),
                Some(format!("{name}: No data").as_str())
            );
        }
    })
    .expect("missing coordination data stays explicit");
}
