#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/views/mod.rs"]
mod views;

use a2m_model::{Applied, live_rows, plan_rows};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext};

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
    cx.update(gpui_kit::init);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(window, cx))
        })
        .expect("open shell")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-live").visible());
        assert!(window.try_find("view-fleet").is_none());
        window.click("nav-fleet", cx);
        assert!(window.find("view-fleet").visible());
        assert!(window.find("fleet-table").visible());
        assert!(window.try_find("view-live").is_none());
        window.click("nav-plans", cx);
        assert!(window.find("view-plans").visible());
        assert!(window.try_find("view-fleet").is_none());
        window.click("plan-row-1", cx);
        assert_eq!(
            window.find("plan-detail").label(),
            Some("sample-delivery · Executing · revision 2")
        );
        window.click("nav-live", cx);
        assert!(window.find("view-live").visible());
        assert!(window.try_find("view-plans").is_none());
    })
    .expect("interact with shell");
}
