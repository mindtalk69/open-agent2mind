#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use std::{cell::Cell, collections::HashSet, rc::Rc};

use gpui_kit::{AppContext, TestAppContext};
use state::{AgentStatus, AppState, ConnectionStatus, KeyState, StateEvent};

fn log_target(id: &str) -> state::RunLogTarget {
    state::RunLogTarget {
        run_id: id.into(),
        project: "proj".into(),
        worktree: id.into(),
        generation: 1,
    }
}

fn log_chunk(offset: u64, text: &str, reset: bool) -> serde_json::Value {
    serde_json::json!({"ok": true, "offset": offset, "size": offset,
        "text": text, "reset": reset})
}

#[test]
fn run_log_joins_partial_lines_and_normalizes_crlf_across_chunks() {
    let target = log_target("run");
    let mut log = state::RunLogState::new(Some(target.clone()));
    assert!(log.apply(&target, 0, &log_chunk(10, "first\r\npar", false)));
    assert_eq!(log.lines, ["first"]);
    assert!(log.apply(&target, 10, &log_chunk(21, "tial\r\ntail\r", false)));
    assert_eq!(log.lines, ["first", "partial"]);
    assert_eq!(log.partial, "tail\r");
    assert!(!log.apply(&target, 21, &log_chunk(21, "", false)));
    assert!(log.apply(&target, 21, &log_chunk(22, "\n", false)));
    assert_eq!(log.lines, ["first", "partial", "tail"]);
    assert!(!log.apply(&target, 22, &log_chunk(25, "end", false)));
    assert_eq!(log.partial, "end");
    assert!(log.apply(&target, 25, &log_chunk(26, "\n", false)));
    assert_eq!(log.lines, ["first", "partial", "tail", "end"]);
}

#[test]
fn run_log_reset_clears_lines_and_partial_even_when_offset_moves_back() {
    let target = log_target("run");
    let mut log = state::RunLogState::new(Some(target.clone()));
    assert!(log.apply(&target, 0, &log_chunk(20, "old\nfragment", false)));
    assert!(log.apply(&target, 20, &log_chunk(4, "new\n", true)));
    assert_eq!(log.lines, ["new"]);
    assert!(log.partial.is_empty());
    assert_eq!(log.offset, 4);
    assert!(log.apply(&target, 4, &log_chunk(0, "", true)));
    assert!(log.lines.is_empty());
    assert!(!log.apply(&target, 0, &log_chunk(0, "", true)));
}

#[test]
fn run_log_caps_lines_and_rejects_stale_or_failed_chunks() {
    let target = log_target("run");
    let mut log = state::RunLogState::new(Some(target.clone()));
    let text: String = (0..5002).map(|n| format!("line {n}\n")).collect();
    assert!(log.apply(&target, 0, &log_chunk(100, &text, false)));
    assert_eq!(log.lines.len(), 5000);
    assert_eq!(log.lines.first().unwrap(), "line 2");
    assert_eq!(log.lines.last().unwrap(), "line 5001");
    let before = log.lines.clone();
    let mut previous_selection = target.clone();
    previous_selection.generation = 0;
    for stale in [log_target("other"), previous_selection] {
        assert!(!log.apply(&stale, 100, &log_chunk(4, "bad\n", true)));
    }
    assert!(!log.apply(&target, 0, &log_chunk(4, "bad\n", true)));
    assert!(!log.apply(&target, 100, &serde_json::json!({"ok": false})));
    assert!(!log.apply(&target, 100, &serde_json::json!({"ok": true})));
    assert_eq!(log.lines, before);
    assert_eq!(log.offset, 100);
}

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

#[test]
fn providers_map_credentials_validation_models_and_bindings() {
    use serde_json::json;
    let response = json!({"providers": {
        "providers": [
            {"id": "primary", "label": "Primary", "kindLabel": "Ignored",
             "validationStatus": "accepted", "validation": {"ok": true, "validatedAt": "now"},
             "endpoint": "https://example.test", "credential": {"masked": "***", "source": "file", "fingerprint": "abc"},
             "models": ["shared", {"id": "object-model"}, "unused"]},
            {"id": "backup", "label": "", "kindLabel": "Backup", "endpoint": "",
             "validationStatus": "accepted", "validation": {"ok": false}, "models": ["shared"]},
            {"id": "unknown", "validationStatus": "registered"},
            {"id": "odd", "label": 4, "models": [null, {}, {"id": 7}], "credential": [], "validation": "bad"}
        ],
        "bindings": [
            {"agent": "other-provider", "provider": "elsewhere", "providerModels": {"elsewhere": "shared"}},
            {"agent": "codex", "provider": "primary", "fallback": ["backup"],
             "providerModels": {"primary": "shared", "backup": "shared"}},
            {"agent": "pi", "provider": "primary", "providerModels": {"primary": "object-model"}},
            {"agent": "later", "provider": "primary", "providerModels": {"primary": "shared"}},
            null
        ]
    }});
    let rows = state::provider_rows(&response);
    assert_eq!(rows.len(), 4);
    let primary = &rows[0];
    assert_eq!(primary.id, "primary");
    assert_eq!(primary.label, "Primary");
    assert_eq!(primary.key_state, KeyState::Accepted);
    assert_eq!(primary.endpoint.as_deref(), Some("https://example.test"));
    assert_eq!(primary.masked_key.as_deref(), Some("***"));
    assert_eq!(primary.key_source.as_deref(), Some("file"));
    assert_eq!(primary.fingerprint.as_deref(), Some("abc"));
    assert_eq!(primary.last_checked.as_deref(), Some("now"));
    assert_eq!(primary.model_count, 3);
    assert_eq!(
        primary
            .models
            .iter()
            .map(|model| (model.model.as_str(), model.used_by.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("shared", Some("codex · default")),
            ("object-model", Some("pi · default")),
            ("unused", None)
        ]
    );
    assert_eq!(
        primary.bound_agents,
        vec![
            ("codex".into(), "Default".into()),
            ("pi".into(), "Default".into()),
            ("later".into(), "Default".into())
        ]
    );
    assert_eq!(rows[1].label, "Backup");
    assert_eq!(rows[1].key_state, KeyState::Rejected);
    assert_eq!(rows[1].endpoint, None);
    assert_eq!(
        rows[1].bound_agents,
        vec![("codex".into(), "Fallback".into())]
    );
    assert_eq!(
        rows[1].models[0].used_by.as_deref(),
        Some("codex · default")
    );
    assert_eq!(rows[2].label, "unknown");
    assert_eq!(rows[2].key_state, KeyState::Unknown);
    assert_eq!(rows[2].model_count, 0);
    assert!(rows[2].models.is_empty());
    assert_eq!(rows[2].masked_key, None);
    assert_eq!(rows[2].last_checked, None);
    assert_eq!(rows[3].label, "odd");
    assert_eq!(rows[3].key_state, KeyState::Unknown);
    assert_eq!(rows[3].model_count, 3);
    assert!(rows[3].models.is_empty());
}

#[test]
fn projects_and_tooling_map_real_state_without_inventing_presence() {
    use serde_json::json;
    use state::{DocPresence::*, ToolState};
    let response = json!({"ok": true,
        "scan": {"agents": [], "projects": [
            {"name": "full", "fleetAgents": ["codex", 42, "pi"], "hasFleet": true,
             "fleet": {"policy": {"orchestrator": "direct"}, "lanes": [{"agent": "codex"}]},
             "docs": {"fleet": true, "log": false, "index": true, "glossary": false},
             "tooling": {"rtk": true, "codexHook": false, "agentsPolicy": false, "claudePolicy": true,
                 "jcodemunch": true, "tokeneconomizer": {"agents": {"pi": false, "codex": true, "odd": "yes"}}}},
            {"name": "legacy", "hasFleet": true, "docs": {"fleet": false, "log": true},
             "tooling": {"rtk": false, "codexHook": true, "agentsPolicy": false,
                 "tokeneconomizer": {"agents": {"ignored": true}}}},
            {"name": "no-lanes", "hasFleet": true, "fleet": {"lanes": []},
             "tooling": {"claudePolicy": false}},
            {"name": "no-fleet", "hasFleet": false, "fleet": {"lanes": [1]},
             "tooling": {"agentsPolicy": true}},
            {"name": "odd", "fleetAgents": {}, "hasFleet": "yes", "docs": {"fleet": 42},
             "fleet": null, "tooling": {"rtk": "yes", "agentsPolicy": "no", "claudePolicy": []}},
            null
        ]},
        "strategy": {"projects": {"full": {"policy": {"orchestrator": "ignored"}, "apply": true},
            "legacy": {"policy": {"orchestrator": "fallback"}}, "odd": {"apply": "true"}}}
    });
    let projects = state::project_rows(&response);
    assert_eq!(projects.len(), 6);
    assert_eq!(projects[0].name, "full");
    assert_eq!(projects[0].orchestrator, "direct");
    assert_eq!(projects[0].workers, vec!["codex", "pi"]);
    assert_eq!(projects[0].docs, [Present, Unknown, Missing, Unknown]);
    assert!(projects[0].has_lanes);
    assert!(projects[0].in_apply);
    assert_eq!(projects[1].orchestrator, "fallback");
    assert!(projects[1].workers.is_empty());
    assert_eq!(projects[1].docs, [Missing, Unknown, Present, Unknown]);
    assert!(projects[1].has_lanes);
    for project in &projects[2..] {
        assert_eq!(project.orchestrator, "");
        assert_eq!(project.docs, [Unknown, Unknown, Unknown, Unknown]);
        assert!(!project.has_lanes);
        assert!(!project.in_apply);
    }
    assert!(projects.iter().all(|project| project.stale_lanes == 0));
    let tools = state::project_tooling_rows(&response);
    assert_eq!(tools.len(), 6);
    assert_eq!(
        tools[0],
        state::ProjectTooling {
            project: "full".into(),
            rtk: ToolState::Installed,
            codex_hook: ToolState::Missing,
            exploration_policy: ToolState::Installed,
            jcodemunch: ToolState::Unknown
        }
    );
    assert_eq!(tools[1].rtk, ToolState::Missing);
    assert_eq!(tools[1].codex_hook, ToolState::Installed);
    assert_eq!(tools[1].exploration_policy, ToolState::Missing);
    assert_eq!(tools[2].exploration_policy, ToolState::Missing);
    assert_eq!(tools[3].exploration_policy, ToolState::Installed);
    for tool in &tools[4..] {
        assert_eq!(tool.rtk, ToolState::Unknown);
        assert_eq!(tool.codex_hook, ToolState::Unknown);
        assert_eq!(tool.exploration_policy, ToolState::Unknown);
    }
    assert!(
        tools
            .iter()
            .all(|tool| tool.jcodemunch == ToolState::Unknown)
    );
    assert_eq!(
        state::agent_tooling_rows(&response),
        vec![
            state::AgentTooling {
                agent: "codex".into(),
                registered: true
            },
            state::AgentTooling {
                agent: "pi".into(),
                registered: false
            }
        ]
    );
}

#[test]
fn state_updates_ignore_failed_or_absent_scan_and_tolerate_odd_keys() {
    use serde_json::json;
    for response in [json!({"ok": false, "scan": {}}), json!({}), json!(null)] {
        assert!(state::state_updates(&response).is_empty());
    }
    for response in [
        json!({"scan": {}}),
        json!({"scan": {"projects": false}, "providers": []}),
        json!({"scan": {"projects": [{"tooling": {"tokeneconomizer": {"agents": []}}}]}}),
    ] {
        assert!(state::provider_rows(&response).is_empty());
        assert!(state::agent_tooling_rows(&response).is_empty());
        assert!(!state::state_updates(&response).is_empty());
    }
    let response = json!({"scan": {"agents": [], "projects": [{}, {"tooling": {"tokeneconomizer": {"agents": {"later": true}}}}]}});
    assert!(state::agent_tooling_rows(&response).is_empty());
    let updates = state::state_updates(&response);
    assert_eq!(updates.len(), 2);
    assert!(matches!(&updates[0], state::FeedUpdate::Fleet(rows) if rows.is_empty()));
    let state::FeedUpdate::Document(a2m_api::Route::State, document) = &updates[1] else {
        panic!("expected raw State document for joined views")
    };
    assert_eq!(document, &response);
    assert!(state::provider_rows(document).is_empty());
    assert_eq!(state::project_rows(document).len(), 2);
    assert_eq!(state::project_tooling_rows(document).len(), 2);
    assert!(state::agent_tooling_rows(document).is_empty());
}

#[test]
fn profiles_map_runtime_default_and_effective_project_counts() {
    use serde_json::json;
    let response = json!({"ok": true, "profiles": {
        "z-lead": {"agent": "codex", "model": "fast", "role_check": "invented"},
        "a-lead": {"agent": "claude", "model": "large"},
        "empty": {}
    }, "default": "a-lead"});
    let state = json!({"scan": {"projects": [
        {"name": "explicit", "fleet": {"policy": {"orchestrator": "z-lead"}}},
        {"name": "implicit"}, {"name": "strategy"},
        {"name": "other", "fleet": {"policy": {"orchestrator": "unlisted"}}}
    ]}, "strategy": {"projects": {"strategy": {"policy": {"orchestrator": "z-lead"}}}}});
    let projects = state::live_project_rows(&state, &json!({}), &response);
    assert_eq!(projects[1].orchestrator, "a-lead");
    let profiles = state::orchestrator_profile_rows(&response, &projects);
    assert_eq!(
        profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["a-lead", "empty", "z-lead"]
    );
    assert_eq!(profiles[0].runtime, "claude");
    assert_eq!(profiles[0].model, "large");
    assert!(profiles[0].is_default);
    assert_eq!(profiles[0].projects, 1);
    assert!(!profiles[2].is_default);
    assert_eq!(profiles[2].runtime, "codex");
    assert_eq!(profiles[2].projects, 2);
    assert!(profiles.iter().all(|p| p.role_check.is_empty()));
    assert_eq!(profiles[1].runtime, "");
    assert_eq!(profiles[1].model, "");
    assert_eq!(profiles[1].projects, 0);
    assert!(state::orchestrator_profile_rows(&json!({}), &projects).is_empty());
    assert!(
        state::live_project_rows(&state, &json!({}), &json!({}))[1]
            .orchestrator
            .is_empty()
    );
}

#[test]
fn audit_joins_stale_counts_by_name_and_ignores_missing_or_error_entries() {
    use serde_json::json;
    let state = json!({"scan": {"projects": [
        {"name": "stale"}, {"name": "missing"}, {"name": "error"}, {"name": "negative"},
        {"name": "overflow"}, {"name": "no-summary"}, {"name": "string"}
    ]}});
    let audit = json!({"projects": {
        "stale": {"summary": {"stale": 3}},
        "error": {"error": "unavailable", "summary": {"stale": 9}},
        "negative": {"summary": {"stale": -1}},
        "overflow": {"summary": {"stale": 4294967296_u64}},
        "no-summary": {}, "string": {"summary": {"stale": "4"}},
        "not-live": {"summary": {"stale": 99}}
    }});
    let rows = state::live_project_rows(&state, &audit, &json!({}));
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].stale_lanes, 3);
    assert!(rows[1..].iter().all(|p| p.stale_lanes == 0));
}

#[test]
fn role_bindings_only_add_matching_roles_to_provider_bound_agents() {
    use serde_json::json;
    let state = json!({"providers": {"providers": [{"id": "primary"}, {"id": "backup"}],
        "bindings": [{"agent": "codex", "provider": "primary", "fallback": ["backup"]}]}});
    let roles = json!({"ok": true, "roles": {
        "orchestrator": {"provider": "primary", "agent": "claude", "model": "large"},
        "reviewer": {"provider": "backup"}, "unmatched": {"provider": "elsewhere"},
        "absent": {}, "odd": "primary"
    }});
    let rows = state::provider_rows_with_roles(&state, &roles);
    assert_eq!(
        rows[0].bound_agents,
        vec![
            ("codex".into(), "Default".into()),
            ("orchestrator".into(), "Role".into())
        ]
    );
    assert_eq!(
        rows[1].bound_agents,
        vec![
            ("codex".into(), "Fallback".into()),
            ("reviewer".into(), "Role".into())
        ]
    );
    assert!(rows.iter().all(|p| p.models.is_empty()));
    for unrecognised in [
        json!({}),
        json!({"roles": []}),
        json!({"bindings": roles["roles"]}),
        json!(null),
    ] {
        assert_eq!(
            state::provider_rows_with_roles(&state, &unrecognised),
            state::provider_rows(&state)
        );
    }
}

#[test]
fn document_arrival_order_and_refreshes_produce_identical_rows() {
    use a2m_api::Route;
    use serde_json::json;
    let documents = [
        (
            Route::State,
            json!({"scan": {"projects": [{"name": "implicit"}, {"name": "explicit", "fleet": {"policy": {"orchestrator": "other"}}}]},
            "providers": {"providers": [{"id": "primary"}]}}),
        ),
        (
            Route::ProjectsAudit,
            json!({"projects": {"implicit": {"summary": {"stale": 2}}}}),
        ),
        (
            Route::OrchestratorProfiles,
            json!({"profiles": {"lead": {"agent": "claude", "model": "large"}, "other": {}}, "default": "lead"}),
        ),
        (
            Route::Roles,
            json!({"roles": {"reviewer": {"provider": "primary"}}}),
        ),
    ];
    let mut first = AppState::default();
    let mut second = AppState::default();
    for index in [0, 1, 2, 3] {
        let (route, value) = &documents[index];
        first.apply_document(route.clone(), value.clone());
    }
    for index in [3, 2, 1, 0] {
        let (route, value) = &documents[index];
        second.apply_document(route.clone(), value.clone());
    }
    assert_eq!(first.projects(), second.projects());
    assert_eq!(first.providers(), second.providers());
    assert_eq!(
        first.orchestrator_profiles(),
        second.orchestrator_profiles()
    );
    assert_eq!(first.projects()[0].orchestrator, "lead");
    assert_eq!(first.projects()[0].stale_lanes, 2);
    assert_eq!(first.orchestrator_profiles()[0].projects, 1);
    assert_eq!(
        first.providers()[0].bound_agents,
        vec![("reviewer".into(), "Role".into())]
    );
    assert!(first.orchestrator_rules().is_empty());
    for (route, value) in &documents {
        assert!(
            !first.apply_document(route.clone(), value.clone()),
            "unchanged rows must not notify"
        );
        assert!(
            !first.apply_document(route.clone(), json!({"ok": false})),
            "failed routes retain rows"
        );
        assert!(
            !first.apply_document(route.clone(), json!({})),
            "unrecognised shapes retain rows"
        );
    }
    first.apply_document(
        Route::OrchestratorProfiles,
        json!({"profiles": {"next": {}}, "default": "next"}),
    );
    assert_eq!(first.projects()[0].orchestrator, "next");
    assert_eq!(first.projects()[1].orchestrator, "other");
    assert_eq!(first.orchestrator_profiles()[0].projects, 1);
    first.apply_document(Route::ProjectsAudit, json!({"projects": {}}));
    assert_eq!(first.projects()[0].stale_lanes, 0);
    first.apply_document(Route::Roles, json!({"roles": {}}));
    assert!(first.providers()[0].bound_agents.is_empty());
    first.apply_document(Route::State, json!({"scan": {"projects": []}}));
    assert!(first.projects().is_empty());
    assert!(first.providers().is_empty());
    assert_eq!(first.orchestrator_profiles()[0].projects, 0);
}
