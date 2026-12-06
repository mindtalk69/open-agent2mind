#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use std::{cell::Cell, collections::HashSet, rc::Rc};

use gpui_kit::{AppContext, TestAppContext};
use state::{AppState, ConnectionStatus, StateEvent};

#[gpui_kit::test]
fn sample_exposes_complete_offline_data(cx: &mut TestAppContext) {
    let state = cx.new(AppState::sample);
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Offline);
        assert_eq!(state.seq(), 4);
        assert_eq!(state.last_sync_at(), Some("2026-12-06T10:00:00.000Z"));
        let runs = state.runs();
        assert!(runs.len() >= 4);
        assert_eq!(
            runs.iter().map(|run| &run.id).collect::<HashSet<_>>().len(),
            runs.len()
        );
        for run in runs {
            assert_eq!(state.run(&run.id), Some(run));
        }
        assert!(state.run("missing").is_none());
        assert_eq!(state.fleet().len(), 8);
        assert_eq!(state.fleet()[0].agent, "codex");
        assert_eq!(state.fleet()[0].model, "gpt-6.1-sol");
        assert_eq!(state.fleet()[0].lane, "core implementation");
        assert!(state.fleet()[0].ready);
        assert!(state.fleet()[0].busy);
        assert_eq!(state.fleet()[0].provider, "native");
        assert_eq!(state.plans().len(), 3);
        for row in state.plans() {
            let plan = state.plan(&row.id).expect("plan detail uses the domain id");
            assert_eq!(plan.id, row.id);
        }
        assert!(state.plan("missing").is_none());
        assert!(state.assessments().len() >= 2);
        assert!(
            state
                .assessments()
                .iter()
                .all(|row| !row.id.is_empty() && !row.state.is_empty())
        );
        assert_eq!(state.coordination().len(), 3);
        assert!(state.coordination().iter().all(|entry| {
            !entry.id.is_empty() && !entry.at.is_empty() && !entry.summary.is_empty()
        }));
    });
}

#[gpui_kit::test]
fn sample_logs_are_available_for_any_run(cx: &mut TestAppContext) {
    let state = cx.new(AppState::sample);
    state.read_with(cx, |state, _| {
        for run_id in [state.runs()[0].id.as_str(), "unknown-run", ""] {
            let lines = state.log(run_id);
            assert_eq!(lines.len(), 500);
            assert_eq!(
                lines.first().map(String::as_str),
                Some("[00:00:01] worker: line 1")
            );
            assert_eq!(
                lines.last().map(String::as_str),
                Some("[00:00:01] worker: line 500")
            );
        }
    });
}

#[gpui_kit::test]
fn sample_emits_one_coherent_change_and_offline_start_keeps_data(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let state = cx.new(|cx| {
        let changes = changes.clone();
        cx.subscribe_self(move |state: &mut AppState, event: &StateEvent, _| {
            assert!(matches!(event, StateEvent::Changed));
            assert_eq!(state.status(), ConnectionStatus::Offline);
            assert!(state.runs().len() >= 4);
            assert_eq!(state.coordination().len(), 3);
            changes.set(changes.get() + 1);
        })
        .detach();
        AppState::sample(cx)
    });
    cx.run_until_parked();
    assert_eq!(changes.get(), 1);
    for _ in 0..2 {
        state.update(cx, AppState::start);
        cx.run_until_parked();
        assert_eq!(changes.get(), 1, "an unchanged status is not an update");
        state.read_with(cx, |state, _| {
            assert_eq!(state.status(), ConnectionStatus::Offline);
            assert_eq!(state.seq(), 4);
            assert_eq!(state.fleet().len(), 8);
            assert_eq!(state.plans().len(), 3);
            assert_eq!(state.log("any").len(), 500);
        });
    }
}
