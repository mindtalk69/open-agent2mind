#[path = "../src/views/fleet.rs"]
mod fleet;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, App, AppContext, Entity, Role, TestAppContext, Window};
use state::{AppState, StateEvent};

fn open_fleet(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(gpui_kit::init);
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| fleet::FleetView::new(&state, window, cx))
        })
        .expect("open Fleet")
    });
    (handle, state)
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
fn sample_rows_expose_all_six_fields_and_coordinator_placeholders(cx: &mut TestAppContext) {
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
                row.model,
                row.lane,
                if row.ready { "Yes" } else { "No" },
                if row.busy { "Yes" } else { "No" },
                row.provider
            );
            assert_eq!(window.find(row.agent).label(), Some(label.as_str()));
        }
        let painted = texts(window);
        for text in ["Claude", "Hermes", "JEV", "Yes", "No"] {
            assert!(
                painted
                    .iter()
                    .any(|item| item.visible() && item.text() == text)
            );
        }
        assert_eq!(
            painted
                .iter()
                .filter(|item| item.visible() && item.text() == "No data")
                .count(),
            3
        );
        assert!(!painted.iter().any(|item| item.text() == "Fleet"));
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
