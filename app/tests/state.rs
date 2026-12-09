#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use std::{cell::Cell, collections::HashSet, rc::Rc};

use gpui_kit::{AppContext, TestAppContext};
use state::{AgentStatus, AppState, ConnectionStatus, KeyState, StateEvent};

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
        assert_eq!(state.fleet().len(), 17);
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
            assert_eq!(state.fleet().len(), 17);
            assert_eq!(state.plans().len(), 3);
            assert_eq!(state.log("any").len(), 500);
        });
    }
}

#[gpui_kit::test]
fn design_selectors_expose_complete_samples_and_keep_them_offline(cx: &mut TestAppContext) {
    let state = cx.new(AppState::sample);
    let snapshot = |state: &AppState| {
        (
            state.providers().to_vec(),
            state.projects().to_vec(),
            state.project_tooling().to_vec(),
            state.agent_tooling().to_vec(),
            state.orchestrator_profiles().to_vec(),
            state.orchestrator_rules().to_vec(),
            state.notices().to_vec(),
            state.recent_dispatches().to_vec(),
            state.summary(),
            state.server_label().to_owned(),
        )
    };
    let before = state.read_with(cx, |state, _| {
        assert_eq!(state.providers().len(), 11);
        let azure = state
            .providers()
            .iter()
            .find(|row| row.id == "azure-openai")
            .unwrap();
        assert_eq!(azure.model_count, 12);
        assert_eq!(azure.models.len(), 12);
        for provider in state.providers() {
            assert_eq!(provider.model_count, provider.models.len());
            assert_eq!(
                provider.key_state,
                if provider.id == "openai" {
                    KeyState::Rejected
                } else {
                    KeyState::Accepted
                }
            );
        }
        assert_eq!(state.projects().len(), 17);
        for (name, count, stale) in [
            ("agent2mind", 12, 0),
            ("sapa-bnn", 12, 0),
            ("bais-malware", 7, 0),
            ("bedool", 6, 1),
        ] {
            let project = state
                .projects()
                .iter()
                .find(|row| row.name == name)
                .unwrap();
            assert_eq!(project.workers.len(), count);
            assert_eq!(project.stale_lanes, stale);
        }
        assert!(
            state
                .projects()
                .iter()
                .filter(|row| row.workers.is_empty())
                .count()
                >= 2
        );
        assert_eq!(state.project_tooling().len(), 9);
        assert_eq!(state.agent_tooling().len(), 17);
        assert_eq!(
            state
                .agent_tooling()
                .iter()
                .filter(|row| !row.registered)
                .count(),
            4
        );
        assert_eq!(state.orchestrator_profiles().len(), 4);
        assert_eq!(
            state
                .orchestrator_profiles()
                .iter()
                .filter(|row| row.is_default)
                .count(),
            1
        );
        assert_eq!(state.orchestrator_rules().len(), 4);
        assert_eq!(state.notices().len(), 4);
        assert_eq!(state.recent_dispatches().len(), 5);
        let summary = state.summary();
        assert_eq!(
            (
                summary.running,
                summary.queued,
                summary.merged_today,
                summary.held,
                summary.reassigned
            ),
            (3, 2, Some(14), 1, Some(9))
        );
        assert_eq!(state.server_label(), "mlk-server");
        assert_eq!(
            state
                .fleet()
                .iter()
                .filter(|row| row.status == AgentStatus::Ready)
                .count(),
            13
        );
        for (agent, status) in [
            ("qwen", AgentStatus::ModelDrift),
            ("omp", AgentStatus::ModelDrift),
            ("freebuff", AgentStatus::NeedsSetup),
            ("kilocode", AgentStatus::NeedsSetup),
        ] {
            assert_eq!(
                state
                    .fleet()
                    .iter()
                    .find(|row| row.agent == agent)
                    .unwrap()
                    .status,
                status
            );
        }
        snapshot(state)
    });
    state.update(cx, AppState::start);
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Offline);
        assert_eq!(snapshot(state), before);
    });
}

#[test]
fn legacy_fleet_rows_default_the_new_fields() {
    let row: state::FleetRow = serde_json::from_str(r#"{"agent":"legacy","model":"sample","lane":"core","ready":true,"busy":false,"provider":"native"}"#).unwrap();
    assert_eq!(row.status, AgentStatus::Ready);
    assert_eq!(row.merged_7d, None);
    assert_eq!(row.flags, None);
    assert_eq!(row.command, None);
    assert!(row.provider_order.is_empty());
}
