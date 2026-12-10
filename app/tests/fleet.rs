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
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Entity, Pixels, Role, ScrollDelta, TestAppContext, Window,
    point, rems,
};
use state::{AgentStatus, AppState, ConnectionStatus, StateEvent};
use views::fleet;

fn open_fleet(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| fleet::FleetView::new(&state, window, cx))
        })
        .expect("open Fleet")
    });
    (handle, state)
}

#[gpui_kit::test]
fn fleet_columns_fit_beside_detail_with_expanded_sidebar(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    cx.update(views::bind_keys);
    let state = cx.new(AppState::sample);
    let longest_model = state.read_with(cx, |state, _| {
        state
            .fleet()
            .iter()
            .max_by_key(|row| row.model.len())
            .unwrap()
            .model
            .clone()
    });
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .expect("open Fleet shell")
    });
    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(1283.), gpui_kit::px(801.)),
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-fleet", cx);
        let list = window.find("fleet-table").bounds();
        let detail = window.find("fleet-detail").bounds();
        assert!(window.find_by_label("Collapse sidebar").visible());
        assert!(list.right() <= detail.left());
        assert!(detail.right() <= window.viewport_size().width);
        assert!(detail.size.width >= rems(20.).to_pixels(window.rem_size()));
        for column in 0..6usize {
            let header = window.within("fleet-table").find(("col-header", column));
            assert!(header.visible());
            assert!(header.bounds().left() >= list.left());
            assert!(
                header.bounds().right() <= list.right(),
                "column {column} clipped: {:?} outside {list:?}",
                header.bounds()
            );
        }
        let model_column = window
            .within("fleet-table")
            .find(("col-header", 3usize))
            .bounds();
        let painted = texts(window);
        let model = painted
            .iter()
            .find(|text| text.visible() && text.text() == longest_model)
            .expect("longest fixture model is painted");
        assert!(model.bounds().left() >= model_column.left());
        assert!(model.bounds().right() <= model_column.right());
        assert!(window.find("fleet-command").visible());
    })
    .unwrap();
}

fn agent_order(window: &Window) -> Vec<String> {
    window
        .find_all_by_role(Role::Row)
        .into_iter()
        .filter(|row| row.visible())
        .filter_map(|row| {
            let label = row.label()?;
            label.split_once(", ").map(|(agent, _)| agent.to_owned())
        })
        .collect()
}

fn sort_by(window: &mut Window, column: &str, cx: &mut App) {
    let header = window.find_by_label(&format!("Sort by {column}"));
    let id = header.path().last().expect("sort control id").clone();
    window.within("fleet-table").click(id, cx);
}

fn assert_order(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    expected: &[&str],
    selected: &str,
) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(agent_order(window), expected);
        assert_eq!(window.find(selected.to_owned()).selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn sample_rows_expose_all_six_fields_and_readonly_detail(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    let rows = state.read_with(cx, |state, _| state.fleet().to_vec());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-fleet").visible());
        assert!(window.find("fleet-table").visible());
        assert_eq!(agent_order(window).len(), 17);
        for row in rows {
            let label = format!(
                "{}, {}, {}, {}, {}, {}",
                row.agent,
                match row.status {
                    AgentStatus::Ready => "Ready",
                    AgentStatus::ModelDrift => "Model drift",
                    AgentStatus::NeedsSetup => "Needs setup",
                },
                if row.lane.is_empty() {
                    "—"
                } else {
                    &row.lane
                },
                if row.model.is_empty() {
                    "—"
                } else {
                    &row.model
                },
                if row.provider.is_empty() {
                    "—"
                } else {
                    &row.provider
                },
                row.merged_7d
                    .map_or_else(|| "—".into(), |(done, total)| format!("{done}/{total}")),
            );
            assert_eq!(window.find(row.agent).label(), Some(label.as_str()));
        }
        assert_eq!(window.find("codex").selected(), Some(true));
        assert_eq!(window.find("fleet-detail").label(), Some("codex"));
        assert!(window.find("fleet-command").visible());
        let painted = texts(window);
        for text in [
            "Fleet",
            "17 agents — coordinators are observed, never dispatched",
            "Offline · Showing last available data",
            "Ready",
            "Model drift",
            "Needs setup",
            "Model",
            "Extra flags",
            "Provider order",
            "1. native · default",
            "Command Hermes will run",
            "codex --approve-for-me --model gpt-6.1-sol",
            "Last dispatches",
            "2026-12-06T10:59:00Z · Sample state selectors · Running",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|item| item.visible() && item.text() == text),
                "missing {text}"
            );
        }
        for label in ["All 17", "Ready 13", "Drift 2", "Needs setup 2"] {
            assert!(window.find_by_label(label).visible());
        }
        let headers = window
            .find_all_by_role(Role::ColumnHeader)
            .into_iter()
            .filter(|header| header.visible())
            .filter_map(|header| header.label().map(str::to_owned))
            .collect::<Vec<_>>();
        for label in ["Provider", "Merged - 7 d"] {
            assert!(
                headers.iter().any(|header| header.contains(label)),
                "{label} header must be visible without horizontal scrolling"
            );
        }
        let table_bounds = window.find("fleet-table").bounds();
        for header in window.find_all_by_role(Role::ColumnHeader) {
            assert!(header.bounds().left() >= table_bounds.left());
            assert!(
                header.bounds().right() <= table_bounds.right(),
                "header {:?} is clipped by the list panel",
                header.label()
            );
        }
        window.scroll(
            "fleet-table",
            ScrollDelta::Pixels(point(-rems(80.).to_pixels(window.rem_size()), Pixels::ZERO)),
            cx,
        );
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "—")
        );
        for label in [
            "Agent",
            "Status",
            "Lane",
            "Model",
            "Provider",
            "Merged - 7 d",
        ] {
            assert!(
                headers.iter().any(|header| header.contains(label)),
                "missing {label} column"
            );
        }
        for label in ["Verify", "Save", "Assign", "Apply"] {
            assert!(window.try_find_by_label(label).is_none());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn unconfigured_agent_detail_explains_missing_provider_and_command(cx: &mut TestAppContext) {
    let (handle, _) = open_fleet(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("freebuff", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("freebuff").selected(), Some(true));
        assert_eq!(window.find("fleet-detail").label(), Some("freebuff"));
        let painted = texts(window);
        for text in ["No provider configured", "Not configured"] {
            assert!(
                painted
                    .iter()
                    .any(|item| item.visible() && item.text() == text),
                "missing {text}"
            );
        }
        assert!(
            !painted
                .iter()
                .any(|item| item.visible() && item.text() == "1. openai · default")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn agent_and_lane_header_clicks_reverse_order_and_preserve_selection(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("codex", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        sort_by(window, "Agent", cx);
    })
    .unwrap();
    assert_order(
        cx,
        handle,
        &[
            "qwen",
            "pi",
            "opencode",
            "omp",
            "muse",
            "kimi",
            "kilocode",
            "grok",
            "goose",
            "freebuff",
            "dsh",
            "copilot",
            "codex",
            "codebuddy",
            "amp",
            "aider",
            "agy",
        ],
        "codex",
    );
    cx.update_window(handle, |_, window, cx| {
        sort_by(window, "Agent", cx);
    })
    .unwrap();
    assert_order(
        cx,
        handle,
        &[
            "agy",
            "aider",
            "amp",
            "codebuddy",
            "codex",
            "copilot",
            "dsh",
            "freebuff",
            "goose",
            "grok",
            "kilocode",
            "kimi",
            "muse",
            "omp",
            "opencode",
            "pi",
            "qwen",
        ],
        "codex",
    );
    cx.update_window(handle, |_, window, cx| {
        window.press("down", cx);
        assert_eq!(window.find("copilot").selected(), Some(true));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        sort_by(window, "Lane", cx);
    })
    .unwrap();
    assert_order(
        cx,
        handle,
        &[
            "freebuff",
            "kilocode",
            "pi",
            "codebuddy",
            "grok",
            "aider",
            "dsh",
            "muse",
            "amp",
            "codex",
            "copilot",
            "goose",
            "kimi",
            "omp",
            "qwen",
            "agy",
            "opencode",
        ],
        "copilot",
    );
    cx.update_window(handle, |_, window, cx| {
        sort_by(window, "Lane", cx);
    })
    .unwrap();
    assert_order(
        cx,
        handle,
        &[
            "opencode",
            "agy",
            "amp",
            "codex",
            "copilot",
            "goose",
            "kimi",
            "omp",
            "qwen",
            "muse",
            "aider",
            "dsh",
            "grok",
            "codebuddy",
            "pi",
            "freebuff",
            "kilocode",
        ],
        "copilot",
    );

    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("copilot").selected(), Some(true));
        assert_eq!(agent_order(window)[0], "opencode");
        // A third click clears sorting and restores the incoming fleet order.
        sort_by(window, "Lane", cx);
    })
    .unwrap();
    assert_order(
        cx,
        handle,
        &[
            "codex",
            "agy",
            "dsh",
            "pi",
            "opencode",
            "codebuddy",
            "copilot",
            "omp",
            "qwen",
            "goose",
            "muse",
            "grok",
            "kimi",
            "aider",
            "amp",
            "freebuff",
            "kilocode",
        ],
        "copilot",
    );
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        assert_eq!(window.find("copilot").selected(), Some(false));
    })
    .unwrap();
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("copilot").selected(), Some(false));
    })
    .unwrap();
}

#[gpui_kit::test]
fn fleet_tracks_state_changes_and_recovers_from_empty(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("fleet-table").is_none());
        let painted = texts(window);
        for text in [
            "No agents",
            "Agents appear here when agent2mind reports a fleet.",
        ] {
            assert!(
                painted
                    .iter()
                    .any(|item| item.visible() && item.text() == text)
            );
        }
    })
    .unwrap();

    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("fleet-table").visible());
        assert_eq!(agent_order(window).len(), 17);
        window.click("omp", cx);
        assert_eq!(window.find("omp").selected(), Some(true));
    })
    .unwrap();
}

fn select_filter(window: &mut Window, label: &str, cx: &mut App) {
    let tab = window.find_by_label(label);
    let id = tab.path().last().expect("filter tab id").clone();
    window.within("fleet-filters").click(id, cx);
}

#[gpui_kit::test]
fn status_tabs_filter_counts_and_replace_hidden_selection(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    let mut selected = "codex".to_owned();
    for (label, status, count) in [
        ("Ready 13", Some(AgentStatus::Ready), 13),
        ("Drift 2", Some(AgentStatus::ModelDrift), 2),
        ("Needs setup 2", Some(AgentStatus::NeedsSetup), 2),
        ("All 17", None, 17),
    ] {
        let expected = state.read_with(cx, |state, _| {
            state
                .fleet()
                .iter()
                .filter(|row| status.as_ref().is_none_or(|status| &row.status == status))
                .map(|row| row.agent.clone())
                .collect::<Vec<_>>()
        });
        if !expected.contains(&selected) {
            selected = expected[0].clone();
        }
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            select_filter(window, label, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(agent_order(window), expected);
            assert_eq!(agent_order(window).len(), count);
            assert_eq!(window.find_by_label(label).selected(), Some(true));
            assert_eq!(window.find("fleet-detail").label(), Some(selected.as_str()));
            assert_eq!(window.find(selected.clone()).selected(), Some(true));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn typing_filters_agent_lane_and_model_without_changing_status_counts(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    for query in ["CoDeX", "FRONTEND", "gpt-6.1", "no-such-agent"] {
        let expected = state.read_with(cx, |state, _| {
            state
                .fleet()
                .iter()
                .filter(|row| {
                    [&row.agent, &row.lane, &row.model]
                        .iter()
                        .any(|value| value.to_lowercase().contains(&query.to_lowercase()))
                })
                .map(|row| row.agent.clone())
                .collect::<Vec<_>>()
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("fleet-filter", cx);
            window.press("secondary-a", cx);
            window.input(query, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(agent_order(window), expected);
            assert!(window.find_by_label("All 17").visible());
            if let Some(first) = expected.first() {
                assert_eq!(window.find(first.clone()).selected(), Some(true));
                assert_eq!(window.find("fleet-detail").label(), Some(first.as_str()));
            } else {
                assert!(
                    texts(window)
                        .iter()
                        .any(|text| text.visible() && text.text() == "No matching agents")
                );
                assert!(
                    texts(window)
                        .iter()
                        .any(|text| text.visible() && text.text() == "Select an agent")
                );
                assert!(window.try_find("fleet-command").is_none());
            }
        })
        .unwrap();
    }
    cx.update_window(handle, |_, window, cx| {
        window.click("fleet-filter", cx);
        window.press("secondary-a", cx);
        window.press("backspace", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(agent_order(window).len(), 17);
        assert_eq!(window.find("codex").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn detail_follows_selection_and_keeps_agent_across_state_replacement(cx: &mut TestAppContext) {
    let (handle, state) = open_fleet(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("agy", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("fleet-detail").label(), Some("agy"));
        let painted = texts(window);
        assert!(painted.iter().any(|text| text.visible()
            && text.text() == "agy --dangerously-skip-permissions --model gemini-4-carbon-medium"));
        assert!(painted.iter().any(|text| text.visible()
            && text.text() == "2026-12-06T10:54:00Z · Sample providers screen · Merged"));
        assert!(
            !painted
                .iter()
                .any(|text| text.visible() && text.text().contains("Sample state selectors"))
        );
        sort_by(window, "Agent", cx);
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("fleet-detail").label(), Some("agy"));
        assert_eq!(window.find("agy").selected(), Some(true));
        assert_eq!(agent_order(window).last().map(String::as_str), Some("agy"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_fleet_loads_with_a_skeleton_until_the_state_document(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let state = cx.new(|cx| AppState::disconnected("mlk-server".into(), cx));
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| fleet::FleetView::new(&state, window, cx))
        })
        .expect("open Fleet")
    });

    // While the first /api/state is pending, the skeleton replaces the empty state.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Live));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let loading = window.find("fleet-loading");
        assert!(loading.visible());
        assert_eq!(loading.label(), Some("Loading fleet"));
        assert!(
            !texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No agents")
        );
    })
    .expect("loading skeleton replaces the empty fleet state");

    // When not loading, the existing empty state is unchanged.
    state.update(cx, |state, _| state.test_status(ConnectionStatus::Offline));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("fleet-loading").is_none());
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "No agents")
        );
    })
    .expect("empty fleet state is unchanged when not loading");
}
