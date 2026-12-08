#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/mod.rs"]
mod views;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, AppContext, Entity, SharedString, TestAppContext};
use state::{AppState, StateEvent};

fn open_plans(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    cx.update(views::bind_keys);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open Plans")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-plans", cx);
    })
    .unwrap();
    (handle, state)
}

fn assert_detail(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    state: &Entity<AppState>,
    id: &str,
) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let plan = state.read(cx).plan(id).unwrap();
        assert_eq!(
            window.find(SharedString::from(id.to_owned())).selected(),
            Some(true)
        );
        assert_eq!(
            window.find("plan-detail").label(),
            Some(
                format!(
                    "{} · {} · revision {}",
                    plan.id, plan.state_label, plan.revision
                )
                .as_str()
            )
        );
        let painted = texts(window);
        assert!(
            painted
                .iter()
                .any(|text| text.visible() && Some(text.text()) == plan.objective.as_deref())
        );
        assert!(window.find("plan-tasks-table").visible());
        for task in &plan.tasks {
            let row = window.find(SharedString::from(format!(
                "plan-task-{}-{}",
                plan.id, task.id
            )));
            assert!(row.visible());
            let label = row.label().expect("task row has accessible cell values");
            assert!(label.starts_with(&task.id));
            assert!(label.contains(task.agent.as_deref().unwrap_or("—")));
            assert!(label.ends_with(&task.attempt.map_or_else(|| "—".into(), |n| n.to_string())));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn pointer_and_keyboard_selection_update_objective_and_tasks(cx: &mut TestAppContext) {
    let (handle, state) = open_plans(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("plans-table").visible());
        window.click("sample-delivery", cx);
    })
    .unwrap();
    assert_detail(cx, handle, &state, "sample-delivery");
    cx.update_window(handle, |_, window, cx| {
        assert!(
            window
                .try_find("plan-task-sample-client-client-shell")
                .is_none()
        );
        window.press("down", cx);
    })
    .unwrap();
    assert_detail(cx, handle, &state, "sample-foundation");
}

#[gpui_kit::test]
fn state_changes_preserve_selected_plan_and_empty_state_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_plans(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("sample-delivery", cx);
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    assert_detail(cx, handle, &state, "sample-delivery");
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    assert_detail(cx, handle, &state, "sample-delivery");
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = texts(window);
        for label in [
            "No plans",
            "Plans appear here when the orchestrator saves one.",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label)
            );
        }
        assert!(window.try_find("plans-table").is_none());
        assert!(window.try_find("plan-detail").is_none());
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    assert_detail(cx, handle, &state, "sample-client");
}

#[gpui_kit::test]
fn offline_notice_is_shown_when_offline(cx: &mut TestAppContext) {
    let (handle, _) = open_plans(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = texts(window);
        let title = painted
            .iter()
            .find(|text| text.visible() && text.text() == "Plans")
            .expect("Plans page title");
        let offline = painted
            .iter()
            .find(|text| text.visible() && text.text() == "Offline · Showing last available data")
            .expect("offline line");
        assert!(title.bounds().bottom() <= offline.bounds().top());
        assert_eq!(title.bounds().left(), offline.bounds().left());
        assert!(texts(window).iter().any(|text| {
            text.visible() && text.text() == "Offline · Showing last available data"
        }));
    })
    .unwrap();
}

#[gpui_kit::test]
fn wide_plans_keeps_project_and_task_attempt_inside_their_panes(cx: &mut TestAppContext) {
    let (handle, _) = open_plans(cx);
    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(1283.), gpui_kit::px(801.)),
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let list = window.find("plans-table").bounds();
        let detail = window.find("plan-detail").bounds();
        assert!(window.find_by_label("Collapse sidebar").visible());
        assert!(list.right() <= detail.left());
        assert!(detail.right() <= window.viewport_size().width);
        for (table, columns) in [("plans-table", 3usize), ("plan-tasks-table", 4)] {
            let bounds = window.find(table).bounds();
            for column in 0..columns {
                let header = window.within(table).find(("col-header", column));
                assert!(header.visible());
                assert!(header.bounds().left() >= bounds.left());
                assert!(
                    header.bounds().right() <= bounds.right(),
                    "{table} column {column} clipped: {:?} outside {bounds:?}",
                    header.bounds()
                );
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn detail_heading_shows_selected_plan_summary(cx: &mut TestAppContext) {
    let (handle, state) = open_plans(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let plan = state.read(cx).plan("sample-client").unwrap();
        let expected = format!(
            "{} · {} · revision {}",
            plan.id, plan.state_label, plan.revision
        );
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == expected),
            "expected detail heading {expected:?}"
        );
        let row = window.find("sample-client");
        let row_label = row.label().unwrap_or_default();
        assert!(
            row_label.contains("queued: 1, ready: 1"),
            "expected counts in sample-client row label, got {row_label:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn plans_stack_at_narrow_width_and_restore_horizontal_split(cx: &mut TestAppContext) {
    let (handle, state) = open_plans(cx);
    for (width, stacked) in [
        (1280., false),
        (800., true),
        (1099., true),
        (1100., false),
        (1280., false),
    ] {
        cx.simulate_window_resize(
            handle,
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(600.)),
        );
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let list = window.find("plans-table").bounds();
            let detail = window.find("plan-detail").bounds();
            assert!(detail.bottom() <= window.viewport_size().height);
            if stacked {
                assert!(list.bottom() <= detail.top());
                assert_eq!(list.left(), detail.left());
            } else {
                assert!(list.right() <= detail.left());
            }
            for (table, column) in [
                ("plans-table", 2usize),
                ("plan-tasks-table", 2),
                ("plan-tasks-table", 3),
            ] {
                let header = window.within(table).find(("col-header", column));
                assert!(header.visible());
                if stacked {
                    assert!(header.bounds().right() <= window.find(table).bounds().right());
                }
            }
        })
        .unwrap();
    }
    assert_detail(cx, handle, &state, "sample-client");
}
