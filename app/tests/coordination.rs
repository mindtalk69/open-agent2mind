#[path = "../src/views/coordination.rs"]
mod coordination;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
use state::{AppState, StateEvent};

fn open_coordination(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| coordination::CoordinationView::new(&state, window, cx))
        })
        .expect("open Coordination")
    });
    (handle, state)
}

#[gpui_kit::test]
fn sample_events_render_newest_first_with_time_and_summary(cx: &mut TestAppContext) {
    let (handle, _) = open_coordination(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-coordination").visible());
        assert!(window.find("coordination-list").visible());
        assert!(texts(window).iter().any(|text| {
            text.visible() && text.text() == "Offline · Showing last available data"
        }));
        let newest = window.find("sample-review").bounds();
        let middle = window.find("sample-assignment").bounds();
        let oldest = window.find("sample-objective").bounds();
        assert!(newest.bottom() <= middle.top());
        assert!(middle.bottom() <= oldest.top());
        let painted = texts(window);
        for (id, iso, at, summary) in [
            (
                "sample-review",
                "2026-12-06T10:00:00Z",
                "Dec 6 · 10:00 UTC",
                "The sample result is ready for independent review.",
            ),
            (
                "sample-assignment",
                "2026-12-06T09:05:00Z",
                "Dec 6 · 09:05 UTC",
                "Hermes assigned the sample implementation after checking its brief.",
            ),
            (
                "sample-objective",
                "2026-12-06T09:00:00Z",
                "Dec 6 · 09:00 UTC",
                "Orchestrator prepared the sample delivery objective.",
            ),
        ] {
            assert!(window.find(id).visible());
            assert_eq!(
                window.find(id).label(),
                Some(format!("{iso} · {summary}").as_str())
            );
            for expected in [at, summary] {
                assert!(
                    painted.iter().any(|text| {
                        text.visible()
                            && text.text() == expected
                            && text.path().contains(&id.into())
                    }),
                    "missing text {expected} in row {id}"
                );
            }
            let time = painted.iter().find(|text| text.text() == at).unwrap();
            let summary = painted.iter().find(|text| text.text() == summary).unwrap();
            assert!(time.bounds().right() <= summary.bounds().left());
            assert_eq!(time.bounds().top(), summary.bounds().top());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_state_renders_on_change_and_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_coordination(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-coordination").visible());
        assert!(window.find("coordination-list").visible());
        let painted = texts(window);
        for expected in [
            "No coordination events",
            "Handoffs between Claude, Hermes and JEV appear here.",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == expected)
            );
        }
        assert!(window.try_find("sample-review").is_none());
    })
    .unwrap();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("sample-review").visible());
        assert!(
            !texts(window)
                .iter()
                .any(|text| text.text() == "No coordination events")
        );
    })
    .unwrap();
}
