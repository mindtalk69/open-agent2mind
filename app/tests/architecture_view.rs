#[path = "../src/architecture.rs"]
mod architecture;
#[path = "../src/views/architecture.rs"]
mod architecture_view;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use architecture::{ArchNodeKind, build_graph};
use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, ScrollDelta, SharedString, TestAppContext,
    WindowBounds, WindowOptions, point, px, size,
};
use state::{AppState, ConnectionStatus, StateEvent};

#[test]
fn edge_points_attach_to_facing_vertical_boundaries() {
    use architecture_view::{Placed, edge_points};

    let upper = Placed {
        id: "upper".into(),
        x: 10.,
        y: 20.,
        w: 100.,
        h: 40.,
    };
    let lower = Placed {
        id: "lower".into(),
        x: 210.,
        y: 200.,
        w: 160.,
        h: 60.,
    };
    assert_eq!(edge_points(&upper, &lower), ((60., 60.), (290., 200.)));
    assert_eq!(edge_points(&lower, &upper), ((290., 200.), (60., 60.)));
    let same_row = Placed { y: 20., ..lower };
    assert_eq!(edge_points(&upper, &same_row), ((60., 60.), (290., 20.)));
    assert_eq!(edge_points(&same_row, &upper), ((290., 80.), (60., 20.)));
}

#[test]
fn edge_emphasis_tracks_selection_at_either_endpoint() {
    use architecture_view::{ArchEdge, EdgeEmphasis, edge_emphasis};

    let edge = ArchEdge {
        from: "lane:core".into(),
        to: "agent:worker".into(),
    };
    assert_eq!(edge_emphasis(&edge, None), EdgeEmphasis::Normal);
    assert_eq!(
        edge_emphasis(&edge, Some("lane:core")),
        EdgeEmphasis::Highlighted
    );
    assert_eq!(
        edge_emphasis(&edge, Some("agent:worker")),
        EdgeEmphasis::Highlighted
    );
    assert_eq!(
        edge_emphasis(&edge, Some("agent:other")),
        EdgeEmphasis::Dimmed
    );
    assert_eq!(edge_emphasis(&edge, Some("worker")), EdgeEmphasis::Dimmed);
}

fn open_architecture(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1600.), px(1200.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| architecture_view::ArchitectureView::new(&state, window, cx)),
        )
        .expect("open Architecture")
    });
    settle(cx, handle);
    (handle, state)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    // Prepaint measures the graph pane; the following frame lays out its bands.
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
}

fn choose_second_project(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.within("arch-project").click("input", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    settle(cx, handle);
}

#[gpui_kit::test]
fn renders_default_project_topology_and_switches_project(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    let graph = state.read_with(cx, |state, _| {
        build_graph(&state.projects()[0], state.fleet(), state.providers(), &[])
    });
    for kind in [
        ArchNodeKind::Coordinator,
        ArchNodeKind::Lane,
        ArchNodeKind::Agent,
        ArchNodeKind::Provider,
    ] {
        assert!(graph.nodes.iter().any(|node| node.kind == kind));
    }
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("view-architecture").visible());
        assert!(window.find("arch-project").visible());
        assert!(window.try_find("arch-detail").is_none());
        for node in &graph.nodes {
            assert!(
                window
                    .find(SharedString::from(format!("arch-node-{}", node.id)))
                    .visible(),
                "{}",
                node.id
            );
        }
    })
    .unwrap();
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-node-coord:codex-lead").visible());
        assert!(window.try_find("arch-node-coord:opus-lead").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn click_details_missing_values_escape_and_keyboard_activation(cx: &mut TestAppContext) {
    let (handle, _) = open_architecture(cx);
    cx.update_window(handle, |_, window, cx| {
        window.click("arch-node-agent:codex", cx)
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        for expected in [
            "Model",
            "gpt-6.1-sol",
            "Lane",
            "core implementation",
            "Provider",
            "native",
            "Status",
            "Ready",
        ] {
            assert!(
                texts(window).iter().any(|text| text.visible()
                    && text.text() == expected
                    && text.path().contains(&"arch-detail".into())),
                "missing {expected}"
            );
        }
        window.press("escape", cx);
        assert!(window.try_find("arch-detail").is_none());
        // Escape leaves focus on the node; Enter activates that focused button.
        window.press("enter", cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        window.click("arch-node-provider:Azure", cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert_eq!(window.find("arch-detail").label(), Some("Azure"));
        let detail: Vec<_> = texts(window)
            .into_iter()
            .filter(|text| text.visible() && text.path().contains(&"arch-detail".into()))
            .collect();
        for label in ["Key state", "Endpoint", "Last checked", "Models"] {
            assert!(detail.iter().any(|text| text.text() == label));
        }
        assert_eq!(detail.iter().filter(|text| text.text() == "—").count(), 4);
    })
    .unwrap();
}

#[gpui_kit::test]
fn selection_survives_refresh_and_graph_rebuilds_from_changed_data(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    cx.update_window(handle, |_, window, cx| {
        window.click("arch-node-agent:codex", cx)
    })
    .unwrap();
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        assert_eq!(window.find("arch-node-agent:codex").focused(), Some(true));
    })
    .unwrap();
    state.update(cx, |state, cx| {
        assert!(state.apply_document(
            a2m_api::Route::State,
            serde_json::json!({"scan": {"projects": [{
                "name": "agent2mind", "fleetAgents": ["codex", "unreported-worker"],
                "fleet": {"policy": {"orchestrator": "updated-lead"}}
            }]}})
        ));
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        assert!(window.find("arch-node-coord:updated-lead").visible());
        assert!(window.find("arch-node-agent:unreported-worker").visible());
        assert!(window.try_find("arch-node-agent:agy").is_none());
        window.click("arch-node-agent:unreported-worker", cx);
    })
    .unwrap();
    settle(cx, handle);
    state.update(cx, |state, cx| {
        *state = AppState::sample(cx);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.try_find("arch-detail").is_none());
        assert!(
            window
                .try_find("arch-node-agent:unreported-worker")
                .is_none()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_name_survives_reordering_and_disappearance_falls_back(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    choose_second_project(cx, handle);
    state.update(cx, |state, cx| {
        *state = AppState::sample(cx);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-node-coord:codex-lead").visible())
    })
    .unwrap();
    for keep_selected in [true, false] {
        state.update(cx, |state, cx| {
            let mut projects = vec![serde_json::json!({"name": "new-first", "fleetAgents": ["agy"], "fleet": {"policy": {"orchestrator": "fallback-lead"}}})];
            if keep_selected {
                projects.insert(0, serde_json::json!({"name": "sapa-bnn", "fleetAgents": ["codex"], "fleet": {"policy": {"orchestrator": "retained-lead"}}}));
            }
            assert!(state.apply_document(a2m_api::Route::State, serde_json::json!({"scan": {"projects": projects}})));
            cx.emit(StateEvent::Changed);
        });
        settle(cx, handle);
        cx.update_window(handle, |_, window, _| {
            let (present, absent) = if keep_selected {
                ("retained-lead", "fallback-lead")
            } else {
                ("fallback-lead", "retained-lead")
            };
            assert!(
                window
                    .find(SharedString::from(format!("arch-node-coord:{present}")))
                    .visible()
            );
            assert!(
                window
                    .try_find(SharedString::from(format!("arch-node-coord:{absent}")))
                    .is_none()
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn empty_projects_show_offline_message_and_recover(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        for expected in ["No projects yet.", "Offline · Showing last available data"] {
            assert!(
                texts(window)
                    .iter()
                    .any(|text| text.visible() && text.text() == expected)
            );
        }
        assert_eq!(window.find("arch-project").disabled(), Some(true));
        assert!(window.try_find("arch-node-coord:opus-lead").is_none());
        assert!(window.try_find("arch-detail").is_none());
    })
    .unwrap();
    state.update(cx, |state, cx| {
        *state = AppState::sample(cx);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-node-coord:opus-lead").visible())
    })
    .unwrap();
}

#[gpui_kit::test]
fn narrow_canvas_wraps_nodes_and_stacks_details_without_horizontal_overflow(
    cx: &mut TestAppContext,
) {
    let (handle, state) = open_architecture(cx);
    let graph = state.read_with(cx, |state, _| {
        build_graph(&state.projects()[0], state.fleet(), state.providers(), &[])
    });
    for width in [420., 1600., 420.] {
        cx.simulate_window_resize(handle, size(px(width), px(700.)));
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            let bounds = window.find("arch-canvas").bounds();
            for node in &graph.nodes {
                let node = window
                    .find(SharedString::from(format!("arch-node-{}", node.id)))
                    .bounds();
                assert!(node.left() >= bounds.left());
                assert!(
                    node.right() <= bounds.right(),
                    "node {node:?} exceeds {bounds:?}"
                );
            }
            let first = window.find("arch-node-coord:opus-lead").bounds();
            let last = window.find("arch-node-coord:jev").bounds();
            assert_eq!(last.top() > first.top(), width < 600.);
            window.click("arch-node-coord:opus-lead", cx);
        })
        .unwrap();
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            let canvas = window.find("arch-canvas").bounds();
            let detail = window.find("arch-detail").bounds();
            assert!(canvas.size.height > px(100.));
            if width < 600. {
                assert!(detail.top() >= canvas.bottom());
            } else {
                assert!(detail.left() >= canvas.right());
            }
            window.scroll("arch-canvas", ScrollDelta::Lines(point(0., -100.)), cx);
            assert!(window.find("arch-node-provider:native").visible());
            window.press("escape", cx);
        })
        .unwrap();
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            window.scroll("arch-canvas", ScrollDelta::Lines(point(0., 100.)), cx);
        })
        .unwrap();
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn no_projects_loads_with_a_skeleton_until_the_state_document(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(|cx| AppState::disconnected("mlk-server".into(), cx));
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| architecture_view::ArchitectureView::new(&state, window, cx))
        })
        .expect("open Architecture")
    });

    // While the first /api/state is pending, the skeleton replaces the
    // "No projects yet." empty text.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let loading = window.find("architecture-loading");
        assert!(loading.visible());
        assert_eq!(loading.label(), Some("Loading architecture"));
        assert!(
            !texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No projects yet.")
        );
    })
    .expect("loading skeleton replaces the empty architecture state");

    // When not loading, the existing empty state is unchanged.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Offline));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("architecture-loading").is_none());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No projects yet.")
        );
    })
    .expect("empty architecture state is unchanged when not loading");
}
