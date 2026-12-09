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

fn snapshot_fixture() -> a2m_api::Snapshot {
    let a2m_api::LiveMessage::Snapshot(message) = serde_json::from_str(include_str!(
        "../../crates/a2m-api/tests/fixtures/sse-initial-snapshot.json"
    ))
    .unwrap() else {
        panic!("expected snapshot fixture")
    };
    message.snapshot
}

#[test]
fn fleet_update_maps_real_state_shape_and_defaults_every_agent() {
    use serde_json::json;
    use state::{FeedUpdate, FleetRow, fleet_update};

    let response = json!({
        "ok": true,
        "scan": {"agents": [
            {"id": "bound", "model": {"value": "live-model"}, "lane": "direct",
             "ready": true, "aiProvider": "ignored", "observedFlags": "--observed", "baseFlags": "--base"},
            {"id": "null-model", "model": {"value": null}, "ready": true,
             "aiProvider": "native", "observedFlags": "", "baseFlags": "--base"},
            {"id": "drift", "model": {"value": "drifted"}, "ready": false},
            {"id": "unready", "model": null, "ready": false},
            {"id": "odd", "model": "wrong-shape", "lane": 3, "ready": "yes",
             "aiProvider": false, "observedFlags": [], "baseFlags": ""},
            null
        ]},
        "strategy": {"agents": [
            {"id": "null-model", "lane": "from-strategy"},
            {"id": "bound", "lane": "ignored"}
        ]},
        "providers": {"bindings": [
            {"agent": "other", "provider": "ignored"},
            {"agent": "bound", "provider": "primary", "fallback": ["second", "third"]}
        ]},
        "summary": {"drift": ["drift", 42]}
    });
    let Some(FeedUpdate::Fleet(rows)) = fleet_update(&response) else {
        panic!("expected fleet update")
    };
    let empty = FleetRow {
        agent: String::new(),
        model: String::new(),
        lane: String::new(),
        ready: false,
        busy: false,
        provider: String::new(),
        status: AgentStatus::NeedsSetup,
        merged_7d: None,
        flags: None,
        command: None,
        provider_order: Vec::new(),
    };
    assert_eq!(
        rows,
        vec![
            FleetRow {
                agent: "bound".into(),
                model: "live-model".into(),
                lane: "direct".into(),
                ready: true,
                provider: "primary".into(),
                status: AgentStatus::Ready,
                flags: Some("--observed".into()),
                provider_order: vec!["primary".into(), "second".into(), "third".into()],
                ..empty.clone()
            },
            FleetRow {
                agent: "null-model".into(),
                lane: "from-strategy".into(),
                ready: true,
                provider: "native".into(),
                status: AgentStatus::Ready,
                flags: Some("--base".into()),
                ..empty.clone()
            },
            FleetRow {
                agent: "drift".into(),
                model: "drifted".into(),
                status: AgentStatus::ModelDrift,
                ..empty.clone()
            },
            FleetRow {
                agent: "unready".into(),
                ..empty.clone()
            },
            FleetRow {
                agent: "odd".into(),
                ..empty.clone()
            },
            empty,
        ]
    );
    for ignored in [
        json!({"ok": false, "scan": {"agents": []}}),
        json!({"ok": true}),
        json!({"scan": {"agents": {}}}),
        json!(null),
    ] {
        assert!(fleet_update(&ignored).is_none());
    }
    assert!(
        matches!(fleet_update(&json!({"scan": {"agents": []}})), Some(FeedUpdate::Fleet(rows)) if rows.is_empty())
    );
}

#[test]
fn live_summary_uses_only_fleet_counts_and_keeps_unavailable_metrics_none() {
    use serde_json::json;
    use state::{Summary, summary_from_snapshot};
    let mut snapshot = snapshot_fixture();
    snapshot.counts = Some(json!({
        "fleet": {"running": 3, "queued": 2, "awaitingOrchestrator": 4, "awaitingHuman": 5,
                  "completed": 99, "reassigned": 99},
        "scope": {"running": 100}
    }));
    assert_eq!(
        summary_from_snapshot(&snapshot),
        Summary {
            running: 3,
            queued: 2,
            held: 9,
            merged_today: None,
            reassigned: None,
        }
    );
    for counts in [
        None,
        Some(json!({})),
        Some(json!({"fleet": {"running": -1, "queued": "2", "awaitingHuman": null}})),
    ] {
        snapshot.counts = counts;
        assert_eq!(summary_from_snapshot(&snapshot), Summary::default());
    }
    snapshot.counts = Some(json!({"fleet": {"awaitingHuman": 2}}));
    assert_eq!(summary_from_snapshot(&snapshot).held, 2);
    snapshot.counts = Some(json!({"fleet": {"awaitingOrchestrator": 3}}));
    assert_eq!(summary_from_snapshot(&snapshot).held, 3);
}

#[test]
fn dispatch_mapping_covers_every_lifecycle_and_busy_uses_lifecycle_only() {
    use a2m_api::Lifecycle::*;
    use state::{DispatchResult as Result, fleet_busy, recent_dispatches};
    let mut snapshot = snapshot_fixture();
    let template = snapshot.tasks[0].clone();
    let cases = [
        (Running, Some(Result::Running), true),
        (Completed, Some(Result::Merged), false),
        (AwaitingReview, Some(Result::Review), false),
        (AwaitingOrchestrator, Some(Result::Held), false),
        (AwaitingHuman, Some(Result::Held), false),
        (Blocked, Some(Result::Held), true),
        (Failed, Some(Result::Failed), false),
        (Queued, Some(Result::Queued), true),
        (VerifyingAssignment, Some(Result::Queued), true),
        (Dispatching, Some(Result::Queued), true),
        (Waiting, None, true),
        (Verifying, None, true),
        (Cancelling, None, true),
        (Cancelled, None, false),
        (Unknown, None, true),
    ];
    snapshot.tasks = cases
        .iter()
        .enumerate()
        .map(|(index, (lifecycle, _, _))| {
            let mut task = template.clone();
            task.id = index.to_string();
            task.agent = Some(format!("agent-{index}"));
            task.lifecycle = *lifecycle;
            // Contradictory legacy flags must not override lifecycle predicates.
            task.active = false;
            task.terminal = !lifecycle.is_terminal();
            task
        })
        .collect();
    let dispatches = recent_dispatches(&snapshot, &[]);
    assert_eq!(
        dispatches.len(),
        cases
            .iter()
            .filter(|(_, result, _)| result.is_some())
            .count()
    );
    for (index, (_, result, busy)) in cases.iter().enumerate() {
        let agent = format!("agent-{index}");
        assert_eq!(
            dispatches
                .iter()
                .find(|row| row.agent == agent)
                .map(|row| &row.result),
            result.as_ref()
        );
        assert_eq!(fleet_busy(&agent, &snapshot), *busy, "{agent}");
    }
    assert!(!fleet_busy("absent", &snapshot));
    // A terminal task for the same agent does not cancel another task's busy state.
    let mut completed = template;
    completed.agent = Some("agent-0".into());
    snapshot.tasks.push(completed);
    assert!(fleet_busy("agent-0", &snapshot));
}

#[test]
fn recent_dispatches_join_lanes_choose_timestamp_sort_and_cap() {
    use state::{FeedUpdate, fleet_update, recent_dispatches};
    let mut snapshot = snapshot_fixture();
    let template = snapshot.tasks[0].clone();
    let Some(FeedUpdate::Fleet(fleet)) = fleet_update(&serde_json::json!({"scan": {"agents": [
        {"id": "pi", "lane": "tests"}
    ]}})) else {
        panic!("expected fleet")
    };
    let mut updated = template.clone();
    updated.updated_at = Some("2026-12-09T03:00:00Z".into());
    updated.started_at = Some("2099-01-01T00:00:00Z".into());
    updated.label = "Updated task".into();
    let mut started = template.clone();
    started.updated_at = None;
    started.started_at = Some("2026-12-09T02:00:00Z".into());
    started.assigned_at = Some("2099-01-01T00:00:00Z".into());
    started.agent = Some("unmatched".into());
    let mut assigned = template.clone();
    assigned.updated_at = None;
    assigned.started_at = None;
    assigned.assigned_at = Some("2026-12-09T01:00:00Z".into());
    assigned.agent = None;
    let mut undated = assigned.clone();
    undated.assigned_at = None;
    snapshot.tasks = vec![undated, assigned, updated, started];
    let rows = recent_dispatches(&snapshot, &fleet);
    assert_eq!(
        rows.iter().map(|row| row.at.as_str()).collect::<Vec<_>>(),
        vec![
            "2026-12-09T03:00:00Z",
            "2026-12-09T02:00:00Z",
            "2026-12-09T01:00:00Z",
            "",
        ]
    );
    assert_eq!(rows[0].lane, "tests");
    assert_eq!(rows[0].work, "Updated task");
    assert_eq!(rows[1].agent, "unmatched");
    assert_eq!(rows[1].lane, "");
    assert_eq!(rows[2].agent, "");
    assert_eq!(rows[2].lane, "");
    snapshot.tasks = (1..=25)
        .map(|day| {
            let mut task = template.clone();
            task.updated_at = Some(format!("2026-12-{day:02}T00:00:00Z"));
            task
        })
        .collect();
    let rows = recent_dispatches(&snapshot, &fleet);
    assert_eq!(rows.len(), 20);
    assert_eq!(rows[0].at, "2026-12-25T00:00:00Z");
    assert_eq!(rows[19].at, "2026-12-06T00:00:00Z");
}
