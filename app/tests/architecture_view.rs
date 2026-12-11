#[path = "../src/views/architecture.rs"]
mod architecture_view;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use architecture_view::{Freshness, Tone, freshness_for, fx_connection, tone_color};
use gpui_kit::base::test_support::texts;
use gpui_kit::component::Theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, Hsla, ScrollDelta, SharedString, TestAppContext,
    WindowBounds, WindowOptions, point, px, size,
};
use state::{AppState, ConnectionStatus, StateEvent};

#[test]
fn freshness_for_tracks_snapshot_and_status() {
    use ConnectionStatus as Status;
    // Without a live snapshot there is no freshness, whatever the status or sync flag.
    for status in [
        Status::Connecting,
        Status::Live,
        Status::Reconnecting { attempt: 2 },
        Status::Polling,
        Status::Offline,
        Status::AuthFailed,
        Status::Stale,
    ] {
        for synced in [false, true] {
            assert_eq!(freshness_for(status, false, synced), None, "{status:?}");
        }
    }
    // With a snapshot the status word maps, and the sync flag passes through.
    for (status, expected) in [
        (Status::Live, Freshness::Live),
        (Status::Polling, Freshness::Live),
        (Status::Stale, Freshness::Stale),
        (Status::Connecting, Freshness::Reconnecting),
        (Status::Reconnecting { attempt: 1 }, Freshness::Reconnecting),
        (Status::Offline, Freshness::Disconnected),
        (Status::AuthFailed, Freshness::Disconnected),
    ] {
        for synced in [false, true] {
            assert_eq!(
                freshness_for(status, true, synced),
                Some((expected, synced)),
                "{status:?} synced={synced}"
            );
        }
    }
}

#[test]
fn tone_color_reads_theme_tokens() {
    let theme = Theme::default();
    for (tone, expected) in [
        (Tone::Cyan, theme.cyan),
        (Tone::Violet, theme.magenta),
        (Tone::Mint, theme.success),
        (Tone::Amber, theme.warning),
        (Tone::Coral, theme.danger),
        (Tone::Idle, theme.muted_foreground),
    ] {
        assert_hsla_eq(tone_color(tone, &theme), expected, tone);
    }
}

#[test]
fn connection_status_maps_to_fx_connection() {
    use ConnectionStatus as Status;
    use architecture_view::arch_fx::FxConnection;

    for (status, expected) in [
        (Status::Live, FxConnection::Connected),
        (Status::Polling, FxConnection::Polling),
        (Status::Connecting, FxConnection::Polling),
        (Status::Reconnecting { attempt: 1 }, FxConnection::Polling),
        (Status::Stale, FxConnection::Stale),
        (Status::Offline, FxConnection::Disconnected),
        (Status::AuthFailed, FxConnection::Unavailable),
    ] {
        assert_eq!(fx_connection(status), expected, "{status:?}");
    }
}

fn assert_hsla_eq(actual: Hsla, expected: Hsla, tone: Tone) {
    for (name, a, e) in [
        ("h", actual.h, expected.h),
        ("s", actual.s, expected.s),
        ("l", actual.l, expected.l),
        ("a", actual.a, expected.a),
    ] {
        assert!(
            (a - e).abs() < 1e-6,
            "{tone:?} {name}: {actual:?} != {expected:?}"
        );
    }
}

/// Minimal /api/state document: two projects with lanes plus one lane-less project.
fn arch_doc() -> serde_json::Value {
    fn scan_agent(id: &str) -> serde_json::Value {
        serde_json::json!({ "id": id, "ready": true, "dispatchable": true })
    }
    fn strategy_agent(id: &str, lane: &str, model: &str) -> serde_json::Value {
        serde_json::json!({ "id": id, "enabled": true, "lane": lane, "model": model })
    }
    serde_json::json!({
        "scan": {
            "agents": [scan_agent("codex"), scan_agent("agy"), scan_agent("pi")],
            "projects": [{"name": "agent2mind"}, {"name": "sapa-bnn"}, {"name": "empty-proj"}],
        },
        "strategy": {
            "agents": [
                strategy_agent("codex", "core implementation", "gpt-6.1-sol"),
                strategy_agent("agy", "UI & frontend", "gemini-3.8-flash-high"),
                strategy_agent("pi", "tests & CI", "gpt-6-astra"),
            ],
            "projects": {
                "agent2mind": {"agents": ["codex", "agy"], "apply": true},
                "sapa-bnn": {"agents": ["pi"], "apply": true},
            },
        },
        "summary": {},
        "gate": null,
        "capabilities": {},
        "health": {},
    })
}

fn apply_arch_fixture(state: &Entity<AppState>, cx: &mut TestAppContext) {
    // `apply_document` reports whether the joined rows changed; the document is
    // stored either way, so the return value is not asserted here.
    state.update(cx, |state, cx| {
        let _ = state.apply_document(a2m_api::Route::State, arch_doc());
        cx.emit(StateEvent::Changed);
    });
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
    // Prepaint measures the map pane; the following frames lay out its world.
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

fn choose_project(cx: &mut TestAppContext, handle: AnyWindowHandle, downs: usize) {
    cx.update_window(handle, |_, window, cx| {
        window.within("arch-project").click("input", cx);
        for _ in 0..downs {
            window.press("down", cx);
        }
        window.press("enter", cx);
    })
    .unwrap();
    settle(cx, handle);
}

#[gpui_kit::test]
fn default_project_renders_panels_cards_and_gate(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("view-architecture").visible());
        assert!(window.find("arch-project").visible());
        assert!(window.try_find("arch-detail").is_none());
        for panel in [
            "arch-panel-orchestrator",
            "arch-panel-hermes",
            "arch-panel-jev",
            "arch-panel-reviewer",
        ] {
            assert!(window.find(SharedString::from(panel)).visible(), "{panel}");
        }
        assert!(window.find("arch-card-codex").visible());
        assert!(window.find("arch-card-agy").visible());
        assert!(window.try_find("arch-card-pi").is_none());
        assert!(window.find("arch-gate").visible());
        for expected in [
            "Architecture",
            "project · 2 lanes mapped",
            "Observing",
            "assignment · Hermes",
            "result · review",
        ] {
            assert!(
                texts(window)
                    .iter()
                    .any(|text| text.visible() && text.text() == expected),
                "missing {expected}"
            );
        }
    })
    .unwrap();
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible());
        assert!(window.try_find("arch-card-codex").is_none());
        assert!(window.try_find("arch-card-agy").is_none());
        assert!(window.find("arch-gate").visible());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "project · 1 lane mapped")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn click_and_keyboard_select_a_card_and_escape_closes_it(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| window.click("arch-card-codex", cx))
        .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        for expected in [
            "codex",
            "core implementation",
            "gpt-6.1-sol",
            "Idle",
            "Ready · project lane",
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
        // Escape leaves focus on the card; Enter activates that focused button.
        window.press("enter", cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        window.click("arch-panel-hermes", cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("arch-detail").label(), Some("Hermes"));
        window.click("arch-gate", cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert_eq!(window.find("arch-detail").label(), Some("Review gate"));
        let detail: Vec<_> = texts(window)
            .into_iter()
            .filter(|text| text.visible() && text.path().contains(&"arch-detail".into()))
            .collect();
        for label in ["Gate", "State", "Awaiting review"] {
            assert!(
                detail.iter().any(|text| text.text() == label),
                "missing {label}"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn selection_survives_refresh_and_clears_when_the_card_is_gone(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| window.click("arch-card-codex", cx))
        .unwrap();
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert_eq!(window.find("arch-detail").label(), Some("codex"));
        assert_eq!(window.find("arch-card-codex").focused(), Some(true));
    })
    .unwrap();
    // Re-derive from a document where codex no longer has a lane: the card is
    // gone, so the selection clears instead of pointing at a stale card.
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["strategy"]["projects"]["agent2mind"]["agents"] = serde_json::json!(["agy"]);
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.try_find("arch-detail").is_none());
        assert!(window.find("arch-card-agy").visible());
        assert!(window.try_find("arch-card-codex").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_name_survives_reordering_and_disappearance_falls_back(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible())
    })
    .unwrap();
    // The selected project vanished from the document: fall back to the first one.
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["scan"]["projects"] = serde_json::json!([{"name": "agent2mind"}]);
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-codex").visible());
        assert!(window.try_find("arch-card-pi").is_none());
    })
    .unwrap();
    // Reordered projects keep the selected project instead of the first one.
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    choose_second_project(cx, handle);
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["scan"]["projects"] = serde_json::json!([{"name": "sapa-bnn"}, {"name": "agent2mind"}]);
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible());
        assert!(window.try_find("arch-card-codex").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_without_cards_shows_the_shell_gate_and_empty_line(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    choose_project(cx, handle, 2);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-panel-orchestrator").visible());
        assert!(window.find("arch-gate").visible());
        assert!(window.try_find("arch-card-codex").is_none());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No agents assigned in this project.")
        );
    })
    .unwrap();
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
        assert!(window.try_find("arch-card-codex").is_none());
        assert!(window.try_find("arch-gate").is_none());
        assert!(window.try_find("arch-detail").is_none());
    })
    .unwrap();
    state.update(cx, |state, cx| {
        *state = AppState::sample(cx);
        cx.emit(StateEvent::Changed);
    });
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-codex").visible())
    })
    .unwrap();
}

#[gpui_kit::test]
fn offline_line_shows_while_a_project_is_selected(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    cx.update_window(handle, |_, window, _| {
        // The sample state is offline, so the header keeps the stale-data line.
        assert!(
            texts(window).iter().any(
                |text| text.visible() && text.text() == "Offline · Showing last available data"
            )
        );
        assert!(window.find("arch-card-codex").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn narrow_width_stacks_the_detail_below_the_world(cx: &mut TestAppContext) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    for width in [420., 1600., 420.] {
        cx.simulate_window_resize(handle, size(px(width), px(700.)));
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| {
            window.click("arch-card-codex", cx);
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
            assert!(window.find("arch-gate").visible());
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

// S3b packet motion. Tasks are fed through the view's `observe_runs` hook (the same diff a
// state change runs); assertions read the motion model before the next frame re-reads the feed.

fn arch_view(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
) -> Entity<architecture_view::ArchitectureView> {
    cx.update_window(handle, |root, _, cx| {
        root.downcast::<gpui_kit::component::Root>()
            .expect("gpui-kit Root")
            .read(cx)
            .view()
            .clone()
            .downcast::<architecture_view::ArchitectureView>()
            .expect("Architecture is the window content")
    })
    .unwrap()
}

/// A task for `agent` in `lifecycle`, cloned from the sample feed so every field is valid.
fn task(
    state: &Entity<AppState>,
    cx: &mut TestAppContext,
    agent: &str,
    lifecycle: a2m_api::Lifecycle,
) -> a2m_api::Task {
    let mut task = state.read_with(cx, |state, _| state.runs()[0].clone());
    task.id = format!("s3b/{agent}");
    task.agent = Some(agent.into());
    // The map opens on agent2mind; packets are scoped to the shown project.
    task.project = Some("agent2mind".into());
    task.source_kind = "dispatch".into();
    task.lifecycle = lifecycle;
    task
}

fn open_map(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    Entity<AppState>,
    Entity<architecture_view::ArchitectureView>,
) {
    let (handle, state) = open_architecture(cx);
    apply_arch_fixture(&state, cx);
    settle(cx, handle);
    let view = arch_view(cx, handle);
    (handle, state, view)
}

#[gpui_kit::test]
fn routes_are_cached_per_edge(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, _| {
        assert!(view.layout_edge_count() > 0);
        assert_eq!(view.cached_routes(), view.layout_edge_count());
    });
}

#[gpui_kit::test]
fn an_idle_map_has_no_packets(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, _| {
        assert_eq!(view.live_packets(), 0);
        assert!(view.live_packet_edges().is_empty());
    });
}

#[gpui_kit::test]
fn a_task_starting_sends_a_packet_on_its_dispatch_route(cx: &mut TestAppContext) {
    let (_, state, view) = open_map(cx);
    let queued = task(&state, cx, "codex", a2m_api::Lifecycle::Queued);
    let running = task(&state, cx, "codex", a2m_api::Lifecycle::Running);
    view.update(cx, |view, _| {
        view.observe_runs(vec![queued]);
        assert_eq!(view.live_packets(), 0, "a queued task sends nothing");
        view.observe_runs(vec![running]);
        assert_eq!(view.live_packets(), 1);
        assert_eq!(view.live_packet_edges(), vec!["dispatch:codex".to_string()]);
    });
}

#[gpui_kit::test]
fn another_projects_task_sends_no_packet(cx: &mut TestAppContext) {
    let (_, state, view) = open_map(cx);
    let mut queued = task(&state, cx, "codex", a2m_api::Lifecycle::Queued);
    let mut running = task(&state, cx, "codex", a2m_api::Lifecycle::Running);
    queued.project = Some("sapa-bnn".into());
    running.project = Some("sapa-bnn".into());
    view.update(cx, |view, _| {
        view.observe_runs(vec![queued]);
        view.observe_runs(vec![running]);
        assert_eq!(view.live_packets(), 0);
        assert!(view.live_packet_edges().is_empty());
    });
}

#[gpui_kit::test]
fn a_task_completing_sends_a_packet_on_its_result_route(cx: &mut TestAppContext) {
    let (_, state, view) = open_map(cx);
    let running = task(&state, cx, "codex", a2m_api::Lifecycle::Running);
    let completed = task(&state, cx, "codex", a2m_api::Lifecycle::Completed);
    view.update(cx, |view, _| {
        view.observe_runs(vec![running]);
        view.observe_runs(vec![completed]);
        assert!(
            view.live_packet_edges()
                .contains(&"result:codex".to_string()),
            "{:?}",
            view.live_packet_edges()
        );
    });
}

#[gpui_kit::test]
fn a_project_switch_drops_packets_and_its_first_look_sends_nothing(cx: &mut TestAppContext) {
    let (handle, state, view) = open_map(cx);
    let queued = task(&state, cx, "codex", a2m_api::Lifecycle::Queued);
    let running = task(&state, cx, "codex", a2m_api::Lifecycle::Running);
    view.update(cx, |view, _| {
        view.observe_runs(vec![queued]);
        view.observe_runs(vec![running]);
        assert_eq!(view.live_packets(), 1);
    });
    // sapa-bnn carries pi; the switch is a new picture, not news: the packets go, and pi's
    // tasks already in the feed when it is first shown send nothing.
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible())
    })
    .unwrap();
    view.update(cx, |view, _| {
        assert_eq!(view.live_packets(), 0, "packets do not survive a switch");
        assert!(view.live_packet_edges().is_empty());
    });
}

// S4b fx. State is fed through the view's `fx_commit_states` hook (the same commit a
// rebuild runs); assertions read the fx model before the next frame re-commits.

#[gpui_kit::test]
fn an_idle_map_has_no_fx_effects(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, cx| {
        assert_eq!(view.fx_counts(cx), (0, 0, 0));
    });
}

#[gpui_kit::test]
fn codex_running_to_completed_gives_one_ripple_and_codex_shifting(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, cx| {
        // Settle the running baseline; its own idle → running shift is the
        // baseline's news and is counted only to take the difference below.
        view.fx_commit_states(vec![("codex".to_string(), "running".to_string())]);
        let before = view.fx_counts(cx);
        assert_eq!(before.2, 0, "unchanged values do not flash");
        view.fx_commit_states(vec![("codex".to_string(), "completed".to_string())]);
        let (ripples, shifting, flashing) = view.fx_counts(cx);
        assert_eq!(ripples - before.0, 1, "running → completed adds one ripple");
        assert_eq!(shifting, 1, "codex carries the shift ring");
        assert_eq!(flashing, 0, "a state shift alone does not flash");
    });
}

#[gpui_kit::test]
fn a_model_change_flashes_the_value(cx: &mut TestAppContext) {
    let (handle, state, view) = open_map(cx);
    view.update(cx, |view, cx| assert_eq!(view.fx_counts(cx).2, 0));
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["strategy"]["agents"][0]["model"] = serde_json::json!("gpt-7-test");
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    view.update(cx, |view, cx| {
        assert!(
            view.fx_counts(cx).2 >= 1,
            "a changed model value flashes"
        );
    });
}

#[gpui_kit::test]
fn the_field_is_seeded_from_the_map_size(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, cx| {
        assert!(view.fx_field(cx).0 >= 12);
    });
}

#[gpui_kit::test]
fn an_offline_source_freezes_the_field(cx: &mut TestAppContext) {
    let (_, state, view) = open_map(cx);
    // The sample state never connected: the field is there but still and muted.
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Offline)
    });
    view.update(cx, |view, cx| {
        let (particles, _, energy, frozen) = view.fx_field(cx);
        assert!(particles >= 12, "the field is seeded even when frozen");
        assert_eq!(energy, 0.0, "an offline source gives the field no energy");
        assert!(frozen, "zero energy freezes the field");
    });
}

#[gpui_kit::test]
fn a_live_source_with_one_running_agent_gives_the_field_energy(cx: &mut TestAppContext) {
    let (handle, state, view) = open_map(cx);
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["capabilities"] = serde_json::json!({
            "agents": [{"id": "codex", "capacity": {"activeRuns": 1}}],
        });
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    view.update(cx, |view, cx| {
        let (_, _, energy, frozen) = view.fx_field(cx);
        assert_eq!(energy, 0.35);
        assert!(!frozen, "live energy keeps the field moving");
    });
}

#[gpui_kit::test]
fn a_live_field_schedules_a_30fps_tick(cx: &mut TestAppContext) {
    let (handle, state, view) = open_map(cx);
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["capabilities"] = serde_json::json!({
            "agents": [{"id": "codex", "capacity": {"activeRuns": 1}}],
        });
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    view.update(cx, |view, _| {
        assert!(view.fx_frame_pending());
    });
}

#[gpui_kit::test]
fn reduced_motion_schedules_no_fx_tick(cx: &mut TestAppContext) {
    let (handle, state, view) = open_map(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    state.update(cx, |state, cx| {
        let mut doc = arch_doc();
        doc["capabilities"] = serde_json::json!({
            "agents": [{"id": "codex", "capacity": {"activeRuns": 1}}],
        });
        let _ = state.apply_document(a2m_api::Route::State, doc);
        cx.emit(StateEvent::Changed);
    });
    settle(cx, handle);
    view.update(cx, |view, _| {
        assert!(!view.fx_frame_pending());
    });
}

#[gpui_kit::test]
fn an_offline_idle_field_schedules_no_tick(cx: &mut TestAppContext) {
    let (handle, _, view) = open_map(cx);
    settle(cx, handle);
    view.update(cx, |view, _| {
        assert!(!view.fx_frame_pending());
    });
}

#[gpui_kit::test]
fn the_fx_scope_names_the_project_and_its_agents(cx: &mut TestAppContext) {
    let (_, _, view) = open_map(cx);
    view.update(cx, |view, _| {
        let scope = view.fx_scope_key();
        assert!(scope.starts_with("agent2mind|"), "{scope}");
        assert!(scope.contains("codex"), "{scope}");
    });
}

#[gpui_kit::test]
fn a_project_switch_resets_fx_to_a_clean_picture(cx: &mut TestAppContext) {
    let (handle, _, view) = open_map(cx);
    view.update(cx, |view, cx| {
        view.fx_commit_states(vec![("codex".to_string(), "running".to_string())]);
        assert!(
            view.fx_counts(cx).0 > 0,
            "the shift fired before the switch"
        );
    });
    // sapa-bnn carries only pi; the switch is a new picture, not news: the live
    // effects go, and codex — not on this map — commits nothing.
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible())
    })
    .unwrap();
    view.update(cx, |view, cx| {
        view.fx_commit_states(vec![("codex".to_string(), "completed".to_string())]);
        assert_eq!(view.fx_counts(cx), (0, 0, 0), "a new scope starts clean");
    });
}

#[gpui_kit::test]
fn a_project_switch_keeps_a_seeded_field(cx: &mut TestAppContext) {
    let (handle, _, view) = open_map(cx);
    choose_second_project(cx, handle);
    cx.update_window(handle, |_, window, _| {
        assert!(window.find("arch-card-pi").visible())
    })
    .unwrap();
    view.update(cx, |view, cx| {
        assert!(view.fx_field(cx).0 >= 12);
    });
}
