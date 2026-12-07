#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/views/mod.rs"]
mod views;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, rems};
use state::{AppState, StateEvent};
use views::assessments::AssessmentsView;

fn open_assessments(
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<AppState>, Entity<AssessmentsView>) {
    cx.update(gpui_kit::init);
    let state = cx.new(AppState::sample);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| AssessmentsView::new(&state, window, cx))
        })
        .expect("open assessments view")
    });
    (handle, state, view)
}

#[gpui_kit::test]
fn master_detail_selects_by_id_and_shows_stages(cx: &mut TestAppContext) {
    let (handle, state, view) = open_assessments(cx);
    let rows = state.read_with(cx, |state, _| state.assessments().to_vec());
    assert!(
        rows.len() >= 2,
        "sample state must expose at least two assessments"
    );
    let first_row_id = format!("assessment-row-{}", rows[0].id);
    let second_row_id = format!("assessment-row-{}", rows[1].id);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        let root = window.find("view-assessments");
        let master = window.find("assessments-table");
        let detail = window.find("assessment-detail");
        assert!(root.visible());
        assert!(master.visible());
        assert!(detail.visible());
        assert!(master.bounds().bottom() <= detail.bounds().top());
        assert!(texts(window).iter().any(|text| {
            text.visible() && text.text() == "Offline · Showing last available data"
        }));

        // The detail contains only the heading and stages, without a second field grid.
        let detail_text: Vec<_> = texts(window)
            .into_iter()
            .filter(|text| text.path().contains(&"assessment-detail".into()))
            .collect();
        assert_eq!(
            detail_text
                .iter()
                .map(|text| text.text())
                .collect::<Vec<_>>(),
            [
                "assessment-sample-client",
                "Ready",
                "Stages",
                "Local",
                "Verification"
            ]
        );
        assert!(
            detail_text[2].bounds().top() - detail_text[0].bounds().bottom()
                <= rems(2.).to_pixels(window.rem_size()),
            "stages should follow the heading without an intervening field grid"
        );

        // Initial selection resolves to the first assessment by domain id.
        assert_eq!(window.find(first_row_id.clone()).selected(), Some(true));
        assert_eq!(window.find(second_row_id.clone()).selected(), Some(false));
        assert_eq!(detail.label(), Some("assessment-sample-client · Ready"));
        let detail_scope = window.within("assessment-detail");
        assert_eq!(detail_scope.find("stage-local").label(), Some("Local"));
        assert_eq!(
            detail_scope.find("stage-verification").label(),
            Some("Verification")
        );

        // Clicking the second row selects it by domain id and emits TableEvent::SelectRow.
        window.click(second_row_id.clone(), cx);
    })
    .expect("click second assessment row");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(second_row_id.clone()).selected(), Some(true));
        assert_eq!(window.find(first_row_id.clone()).selected(), Some(false));
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("assessment-sample-delivery · Executing")
        );
        assert!(
            window
                .within("assessment-detail")
                .find("stage-local")
                .visible()
        );
        assert!(
            window
                .within("assessment-detail")
                .find("stage-verification")
                .visible()
        );

        // Keyboard navigation moves table selection and clears on Escape.
        window.press("up", cx);
    })
    .expect("press up");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(first_row_id.clone()).selected(), Some(true));
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("assessment-sample-client · Ready")
        );

        window.press("down", cx);
    })
    .expect("press down");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(second_row_id.clone()).selected(), Some(true));
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("assessment-sample-delivery · Executing")
        );

        window.press("escape", cx);
    })
    .expect("press escape");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(first_row_id.clone()).selected(), Some(false));
        assert_eq!(window.find(second_row_id.clone()).selected(), Some(false));
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("No assessment selected")
        );

        // Re-select the second row before a StateEvent::Changed update.
        window.click(second_row_id.clone(), cx);
    })
    .expect("re-select second assessment");
    cx.run_until_parked();

    cx.update(|cx| {
        assert_eq!(view.read(cx).selected_id(), Some(rows[1].id.as_str()));
    });

    // Emitting StateEvent::Changed preserves selection by domain id.
    state.update(cx, |_, cx| {
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(second_row_id).selected(), Some(true));
        assert_eq!(window.find(first_row_id).selected(), Some(false));
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("assessment-sample-delivery · Executing")
        );
    })
    .expect("keep selected id after StateEvent::Changed");
}

#[gpui_kit::test]
fn empty_state_renders_and_recovers_inside_shell(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(views::bind_keys);
    let state = cx.new(|_| AppState::default());
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open shell")
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-assessments", cx);

        assert!(window.find("view-assessments").visible());
        assert!(window.try_find("assessments-table").is_none());
        assert!(window.try_find("assessment-detail").is_none());
        assert!(window.find("assessments-empty").visible());
        assert!(window.find_by_label("No assessments").visible());
        assert!(
            window
                .find_by_label("Assessments appear here when Hermes checks a task.")
                .visible()
        );
    })
    .expect("render empty assessments state");

    // Populate AppState::sample and verify master-detail replaces the empty state.
    state.update(cx, |state, cx| {
        *state = AppState::sample(cx);
    });
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("assessments-empty").is_none());
        assert!(window.find("assessments-table").visible());
        assert!(window.find("assessment-detail").visible());
        assert_eq!(
            window.find("assessment-detail").label(),
            Some("assessment-sample-client · Ready")
        );
    })
    .expect("recover from empty state to master-detail");
}
