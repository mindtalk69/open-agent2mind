#[path = "../src/views/live.rs"]
mod live;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Entity, ScrollDelta, SharedString, TestAppContext, point,
};
use state::{AppState, StateEvent};

fn open_runs(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>, Vec<SharedString>) {
    cx.update(gpui_kit::init);
    let state = cx.new(AppState::sample);
    let ids = state.read_with(cx, |state, _| {
        state
            .runs()
            .iter()
            .map(|run| run.id.clone().into())
            .collect()
    });
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| live::LiveView::new(&state, window, cx))
        })
        .expect("open Runs")
    });
    (handle, state, ids)
}

fn assert_selected(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &SharedString) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(id.clone()).selected(), Some(true));
        assert_eq!(
            window.find("run-log").label(),
            Some(format!("Log for {id}").as_str())
        );
        let selected = window.find("selected-run");
        assert!(selected.visible());
        assert!(selected.bounds().top() > window.find("runs-table").bounds().bottom());
        assert!(window.find("run-log").bounds().top() >= selected.bounds().bottom());
        let log_id = SharedString::from(format!("run-lines-{id}"));
        let lines = texts(window);
        let lines: Vec<_> = lines
            .iter()
            .filter(|line| line.visible() && line.path().contains(&log_id.clone().into()))
            .collect();
        // AppState::sample currently shares the same 500-line fixture for every run.
        // Check the actual painted tail under the newly selected run's identity.
        assert!(
            lines
                .iter()
                .any(|line| line.text() == "[00:00:01] worker: line 500")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn scrolling_up_keeps_the_log_position_on_state_changes(cx: &mut TestAppContext) {
    let (handle, state, ids) = open_runs(cx);
    assert_selected(cx, handle, &ids[0]);
    let before = cx
        .update_window(handle, |_, window, cx| {
            window.scroll("run-log", ScrollDelta::Lines(point(0., 12.)), cx);
            let lines: Vec<_> = texts(window)
                .iter()
                .filter(|line| line.visible())
                .map(|line| line.text().to_owned())
                .collect();
            assert!(
                !lines
                    .iter()
                    .any(|line| line == "[00:00:01] worker: line 500")
            );
            lines
        })
        .unwrap();
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let after: Vec<_> = texts(window)
            .iter()
            .filter(|line| line.visible())
            .map(|line| line.text().to_owned())
            .collect();
        assert_eq!(after, before);
        window.click(ids[1].clone(), cx);
    })
    .unwrap();
    assert_selected(cx, handle, &ids[1]);
}

#[gpui_kit::test]
fn click_and_arrow_selection_change_the_active_run_log(cx: &mut TestAppContext) {
    let (handle, _, ids) = open_runs(cx);
    assert_selected(cx, handle, &ids[0]);
    cx.update_window(handle, |_, window, cx| {
        assert!(window.find("runs-table").visible());
        window.click(ids[1].clone(), cx);
    })
    .unwrap();
    assert_selected(cx, handle, &ids[1]);
    cx.update_window(handle, |_, window, cx| window.press("down", cx))
        .unwrap();
    assert_selected(cx, handle, &ids[2]);
}

#[gpui_kit::test]
fn state_changes_preserve_selection_and_empty_state_recovers(cx: &mut TestAppContext) {
    let (handle, state, ids) = open_runs(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(ids[2].clone(), cx);
    })
    .unwrap();
    assert_selected(cx, handle, &ids[2]);
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    assert_selected(cx, handle, &ids[2]);

    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("runs-empty").label(), Some("No runs yet"));
        for expected in ["Runs", "Offline · Showing last available data"] {
            assert!(
                texts(window)
                    .iter()
                    .any(|text| text.visible() && text.text() == expected)
            );
        }
        assert!(window.try_find("runs-table").is_none());
        assert!(window.try_find("run-log").is_none());
    })
    .unwrap();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    assert_selected(cx, handle, &ids[0]);
}

#[gpui_kit::test]
fn offline_notice_is_shown_when_offline(cx: &mut TestAppContext) {
    let (handle, _, _) = open_runs(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "Runs")
        );
        assert!(texts(window).iter().any(|text| {
            text.visible() && text.text() == "Offline · Showing last available data"
        }));
    })
    .unwrap();
}

#[gpui_kit::test]
fn log_header_shows_selected_run_and_line_count(cx: &mut TestAppContext) {
    let (handle, state, ids) = open_runs(cx);
    for id in &ids[..2] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(id.clone(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let expected = {
                let state = state.read(cx);
                let run = state.run(id).unwrap();
                let selected = format!("{} · {}", run.agent.as_deref().unwrap_or("—"), run.label);
                assert_eq!(window.find("selected-run").label(), Some(selected.as_str()));
                assert!(
                    texts(window)
                        .iter()
                        .any(|text| text.visible() && text.text() == selected)
                );
                let label = if run.label.is_empty() {
                    id.as_ref()
                } else {
                    run.label.as_str()
                };
                format!("Log · {label} · {} lines", state.log(id).len())
            };
            assert!(
                texts(window)
                    .iter()
                    .any(|text| text.visible() && text.text() == expected),
                "expected log header {expected:?}"
            );
        })
        .unwrap();
    }
}
