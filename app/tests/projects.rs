#[path = "../src/views/projects.rs"]
mod projects;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, SharedString, TestAppContext};
use state::{AppState, ConnectionStatus, StateEvent};

fn open_projects(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
    });
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| projects::ProjectsView::new(&state, window, cx))
        })
        .expect("open Projects")
    });
    (handle, state)
}

#[gpui_kit::test]
fn projects_table_renders_all_17_rows_and_column_states(cx: &mut TestAppContext) {
    let (handle, state) = open_projects(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-projects").visible());
        assert!(window.find("projects-table").visible());

        let projects = state.read(cx).projects();
        assert_eq!(projects.len(), 17);
        for project in projects {
            assert!(
                window
                    .find(SharedString::from(project.name.clone()))
                    .visible(),
                "expected row {} to be visible",
                project.name
            );
        }

        let agent2mind_row = window.find("agent2mind");
        let agent2mind = agent2mind_row.label().unwrap_or_default();
        assert!(
            agent2mind.contains("12 · codex, agy, dsh +9"),
            "agent2mind label was {agent2mind:?}"
        );
        assert!(agent2mind.contains("Up to date"));
        assert!(agent2mind.contains("Yes"));

        let bedool_row = window.find("bedool");
        let bedool = bedool_row.label().unwrap_or_default();
        assert!(bedool.contains("1 stale"), "bedool label was {bedool:?}");

        let fleet_geo_row = window.find("fleet-geo-mcp");
        let fleet_geo = fleet_geo_row.label().unwrap_or_default();
        assert!(
            fleet_geo.contains("No lanes"),
            "fleet-geo-mcp label was {fleet_geo:?}"
        );

        assert_eq!(
            window.find("doc-fleet-geo-mcp-I").label(),
            Some("Index missing")
        );
        assert_eq!(
            window.find("doc-fleet-geo-mcp-L").label(),
            Some("Log missing")
        );
        assert_eq!(
            window.find("doc-fleet-geo-mcp-S").label(),
            Some("Schema present")
        );
        assert_eq!(
            window.find("doc-fleet-geo-mcp-G").label(),
            Some("Glossary present")
        );
        assert_eq!(
            window.find("doc-agent2mind-I").label(),
            Some("Index present")
        );

        let painted = texts(window);
        for label in ["Yes", "No"] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label),
                "In Apply must show read-only {label} text"
            );
        }
        assert!(
            painted
                .iter()
                .any(|text| text.visible() && text.text() == "Projects")
        );
        assert!(painted.iter().any(|text| {
            text.visible()
                && text.text() == "Each project picks its workers and an orchestrator profile"
        }));
    })
    .unwrap();
}

#[gpui_kit::test]
fn selecting_row_shows_detail_and_survives_state_change(cx: &mut TestAppContext) {
    let (handle, state) = open_projects(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-detail").is_none());
        window.click("bedool", cx);
    })
    .unwrap();

    let assert_bedool_detail = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("bedool").selected(), Some(true));
            let detail = window.find("project-detail");
            assert!(detail.visible());
            assert_eq!(detail.label(), Some("bedool"));
            let painted = texts(window);
            assert!(painted.iter().any(|t| t.visible() && t.text() == "bedool"));
            assert!(painted.iter().any(|t| {
                t.visible()
                    && t.text() == "Workers (6): codex, agy, dsh, pi, opencode, codebuddy"
            }));
            assert!(painted.iter().any(|t| {
                t.visible()
                    && t.text()
                        == "Documents: Schema present · Index present · Log present · Glossary present"
            }));
            assert!(
                painted
                    .iter()
                    .any(|t| t.visible() && t.text() == "Lanes: 1 stale (stale: 1)")
            );
        })
        .unwrap();
    };

    assert_bedool_detail(cx);

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    assert_bedool_detail(cx);

    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    assert_bedool_detail(cx);
}

#[gpui_kit::test]
fn empty_state_renders_message_and_recovers(cx: &mut TestAppContext) {
    let (handle, state) = open_projects(cx);
    cx.run_until_parked();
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
            "No projects",
            "Projects appear here when agent2mind reports a fleet audit.",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label),
                "missing empty state text {label:?}"
            );
        }
        assert!(window.try_find("projects-table").is_none());
        assert!(window.try_find("project-detail").is_none());
    })
    .unwrap();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-table").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn offline_notice_is_shown_when_offline(cx: &mut TestAppContext) {
    let (handle, _) = open_projects(cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(texts(window).iter().any(|text| {
            text.visible() && text.text() == "Offline · Showing last available data"
        }));
    })
    .unwrap();
}

#[gpui_kit::test]
fn unknown_documents_render_dash_and_unknown_accessibility_label(cx: &mut TestAppContext) {
    let (handle, state) = open_projects(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        state.apply_document(
            a2m_api::Route::State,
            serde_json::json!({"scan": {"projects": [{"name": "unknown-project"}]}}),
        );
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let painted = texts(window);
        for (letter, name) in [
            ("S", "Schema"),
            ("I", "Index"),
            ("L", "Log"),
            ("G", "Glossary"),
        ] {
            let id = format!("doc-unknown-project-{letter}");
            assert_eq!(
                window.find(SharedString::from(id.clone())).label(),
                Some(format!("{name} unknown").as_str())
            );
            assert!(painted.iter().any(|text| text.visible()
                && text.text() == "—"
                && text.path().contains(&id.clone().into())));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_projects_load_with_a_skeleton_until_the_state_document(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(|cx| AppState::disconnected("mlk-server".into(), cx));
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| projects::ProjectsView::new(&state, window, cx))
        })
        .expect("open Projects")
    });

    // While the first /api/state is pending, the skeleton replaces the empty state.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let loading = window.find("projects-loading");
        assert!(loading.visible());
        assert_eq!(loading.label(), Some("Loading projects"));
        assert!(
            !texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No projects")
        );
    })
    .expect("loading skeleton replaces the empty projects state");

    // When not loading, the existing empty state is unchanged.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Offline));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("projects-loading").is_none());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No projects")
        );
    })
    .expect("empty projects state is unchanged when not loading");
}
