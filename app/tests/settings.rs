#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/views/settings.rs"]
mod settings;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;

use gpui_kit::base::test_support::texts;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, Role, SharedString, TestAppContext, WindowBounds,
    WindowOptions, px, size,
};
use state::{AppState, StateEvent};

fn open_settings(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
    });
    let state = cx.new(AppState::sample);
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(1440.), px(1100.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| settings::SettingsView::new(&state, window, cx)),
        )
        .expect("open Settings")
    });
    (handle, state)
}

fn choose_by_keys(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    select: &str,
    key: &str,
    count: usize,
) {
    cx.update_window(handle, |_, window, cx| {
        window
            .within(SharedString::from(select.to_owned()))
            .click("input", cx);
        for _ in 0..count {
            window.press(key, cx);
        }
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn assert_match(cx: &mut TestAppContext, handle: AnyWindowHandle, rule: usize, profile: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("try-result").label(),
            Some(format!("Rule {rule} · {profile} would lead").as_str())
        );
        assert!(
            texts(window).iter().any(|text| text.visible()
                && text.text() == format!("Rule {rule} · {profile} would lead"))
        );
        let rules = window
            .within("orchestrator-rules")
            .find_all_by_role(Role::ListItem);
        assert_eq!(rules.len(), 4);
        for (ix, row) in rules.iter().enumerate() {
            assert_eq!(row.selected(), Some(ix + 1 == rule));
            assert!(row.label().unwrap().starts_with(&format!("{}.", ix + 1)));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn profiles_rules_and_disabled_sections(cx: &mut TestAppContext) {
    let (handle, _) = open_settings(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let profiles = window
            .within("orchestrator-profiles")
            .find_all_by_role(Role::Row);
        assert_eq!(profiles.len(), 4);
        assert_eq!(
            profiles
                .iter()
                .filter(|row| row.label().unwrap().contains("(default)"))
                .count(),
            1
        );
        let rules = window
            .within("orchestrator-rules")
            .find_all_by_role(Role::ListItem);
        assert_eq!(
            rules
                .iter()
                .map(|rule| rule.label().unwrap())
                .collect::<Vec<_>>(),
            [
                "1. Project is sapa-bnn → codex-lead",
                "2. Task type is ui → agy-ui",
                "3. Task type is docs or tests, and difficulty is moderate → sonnet-quick",
                "4. Anything else → opus-lead",
            ]
        );
        for section in [
            "general",
            "appearance",
            "hermes",
            "dispatch",
            "connection",
            "notifications",
        ] {
            let id = SharedString::from(format!("settings-section-{section}"));
            assert_eq!(window.find(id.clone()).disabled(), Some(true));
            window.click(id, cx);
            assert_eq!(
                window.find("settings-entry-orchestrators").selected(),
                Some(true)
            );
        }
        assert!(
            texts(window)
                .iter()
                .filter(|text| text.visible() && text.text() == "Not in this version")
                .count()
                >= 6
        );
    })
    .unwrap();
    assert_match(cx, handle, 4, "opus-lead");
}

#[gpui_kit::test]
fn try_it_uses_first_match_and_difficulty_without_saving(cx: &mut TestAppContext) {
    let (handle, state) = open_settings(cx);
    let before = state.read_with(cx, |state, _| {
        (
            state.orchestrator_profiles().to_vec(),
            state.orchestrator_rules().to_vec(),
        )
    });
    choose_by_keys(cx, handle, "try-project", "down", 1);
    assert_match(cx, handle, 1, "codex-lead");
    choose_by_keys(cx, handle, "try-task-type", "up", 3);
    assert_match(cx, handle, 1, "codex-lead");
    choose_by_keys(cx, handle, "try-project", "up", 1);
    assert_match(cx, handle, 2, "agy-ui");
    choose_by_keys(cx, handle, "try-task-type", "down", 1);
    assert_match(cx, handle, 3, "sonnet-quick");
    choose_by_keys(cx, handle, "try-difficulty", "down", 1);
    assert_match(cx, handle, 4, "opus-lead");
    choose_by_keys(cx, handle, "try-difficulty", "up", 1);
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    cx.run_until_parked();
    assert_match(cx, handle, 3, "sonnet-quick");
    state.read_with(cx, |state, _| {
        assert_eq!(
            (state.orchestrator_profiles(), state.orchestrator_rules()),
            (before.0.as_slice(), before.1.as_slice())
        );
    });
}

#[gpui_kit::test]
fn empty_settings_recover_on_state_change(cx: &mut TestAppContext) {
    let (handle, state) = open_settings(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("try-result").label(),
            Some("No matching rule · —")
        );
        assert_eq!(window.find("try-project").disabled(), Some(true));
        let painted = texts(window);
        for label in ["No profiles", "No routing rules"] {
            assert!(
                painted
                    .iter()
                    .any(|text| text.visible() && text.text() == label)
            );
        }
    })
    .unwrap();
    state.update(cx, |state, cx| *state = AppState::sample(cx));
    cx.run_until_parked();
    assert_match(cx, handle, 4, "opus-lead");
}

#[gpui_kit::test]
fn live_profiles_show_unknown_role_check_and_no_invented_rules(cx: &mut TestAppContext) {
    let (handle, state) = open_settings(cx);
    state.update(cx, |state, cx| {
        *state = AppState::default();
        state.apply_document(a2m_api::Route::OrchestratorProfiles, serde_json::json!({
            "profiles": {"live-lead": {"agent": "codex", "model": "live-model"}}, "default": "live-lead"
        }));
        state.apply_document(a2m_api::Route::State, serde_json::json!({"scan": {"projects": [{"name": "live-project"}]}}));
        cx.emit(StateEvent::Changed);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("orchestrator-profile-live-lead").label(),
            Some("live-lead (default), codex, live-model, —, 1")
        );
        assert!(
            texts(window)
                .iter()
                .any(|t| t.visible() && t.text() == "No routing rules")
        );
        assert_eq!(
            window.find("try-result").label(),
            Some("No matching rule · —")
        );
    })
    .unwrap();
}
