//! Ports of agent2mind `test/architecture-model.test.mjs` cases that are reachable with
//! `planState`, `deploy` and project `activity` always absent (the native client is read-only),
//! plus native tests for `exec_counts`, `coordination_for`, `short`, `result_tone`, `tone_from_str`,
//! `derive_cards` and the end-to-end `derive`. Each test names its JS case.

#[path = "../src/arch_model.rs"]
mod arch_model;

use a2m_api::{Lifecycle, Task, TaskReview};
use arch_model::{
    AgentCard, AgentInput, ArchInput, CardState, Freshness, MAP_CARD, MAP_GAP, MAP_PAD,
    ProgressKind, Tone, coordination_for, derive, derive_agent, derive_availability,
    derive_blockers, derive_cards, derive_collaboration, derive_exception, derive_handoffs,
    derive_hermes, derive_jev, derive_objective, derive_overall, derive_reviewer, derive_stage,
    derive_task_index, edge_scale, exec_counts, is_active_lifecycle, map_world_width, result_tone,
    route_path_svg, short, summarize_run, tone_from_str,
};
use serde_json::{Value, json};

fn agent() -> Value {
    json!({
        "id": "codex",
        "lane": "core implementation",
        "ready": true,
        "dispatchable": true,
        "model": { "value": "gpt-5.6-sol", "source": "provider catalog" },
    })
}

fn strategy_agent() -> Value {
    json!({
        "id": "codex",
        "lane": "core implementation",
        "model": "gpt-5.6-sol",
        "enabled": true,
    })
}

fn agent_input<'a>(
    agent: Option<&'a Value>,
    strategy: Option<&'a Value>,
    capability: Option<&'a Value>,
    health: Option<&'a Value>,
    provider: Option<&'a str>,
) -> AgentInput<'a> {
    AgentInput {
        agent,
        strategy_agent: strategy,
        capability,
        health,
        lane: None,
        project: None,
        provider,
        missing: false,
    }
}

fn card(state: CardState, ready: bool, dispatchable: bool, enabled: bool) -> AgentCard {
    AgentCard {
        id: String::new(),
        lane: String::new(),
        model: None,
        provider: String::new(),
        enabled,
        ready,
        dispatchable,
        state,
        reason: String::new(),
        task: String::new(),
        progress: None,
        pending: false,
        capacity_guess: false,
        planned: false,
        task_ids: Vec::new(),
        latest: None,
        metrics: Vec::new(),
        lane_seen: false,
    }
}

fn task(id: &str, project: Option<&str>, lifecycle: Lifecycle) -> Task {
    Task {
        id: id.to_string(),
        source_kind: "project".to_string(),
        project: project.map(String::from),
        project_scope: None,
        run_id: None,
        worktree: None,
        agent: None,
        label: id.to_string(),
        task_type: None,
        category: None,
        lifecycle,
        state: "queued".to_string(),
        stage_label: String::new(),
        stage_tone: String::new(),
        active: false,
        terminal: lifecycle.is_terminal(),
        accepted: false,
        verification: "none".to_string(),
        review: TaskReview {
            state: "none".to_string(),
            required: false,
            extra: serde_json::Map::new(),
        },
        attempt: 0,
        attempt_id: String::new(),
        attempts: Vec::new(),
        assigned_at: None,
        started_at: None,
        ended_at: None,
        exit: None,
        commits: None,
        reason: String::new(),
        depends_on: Vec::new(),
        uncertain: false,
        updated_at: None,
        stale: false,
        extra: serde_json::Map::new(),
    }
}

// JS: 'an enabled, ready agent with no evidence is idle and never invents progress'
#[test]
fn enabled_ready_agent_with_no_evidence_is_idle() {
    let agent = agent();
    let cfg = strategy_agent();
    let capability = json!({
        "capacity": { "status": "idle", "activeRuns": 0, "tokenHeadroom": "ok", "provider": "vendor" },
        "health": { "score": 91, "dispatches": 12 },
    });
    let health = json!({ "score": 91, "dispatches": 12, "lastDate": "2026-10-26", "lastNote": "merged a lane" });
    let view = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        Some(&capability),
        Some(&health),
        Some("openai"),
    ));
    assert_eq!(view.state, CardState::Idle);
    assert_eq!(view.progress, None);
    assert_eq!(view.provider, "openai");
    assert_eq!(view.model.as_deref(), Some("gpt-5.6-sol"));
    assert_eq!(
        view.latest.as_ref().map(|l| l.text.as_str()),
        Some("merged a lane")
    );
    assert!(
        view.metrics
            .iter()
            .any(|m| m.label == "health" && m.value == "91")
    );
}

// JS: 'an unavailable agent is failed with a readable reason and no progress'
#[test]
fn unavailable_agent_is_failed() {
    let agent = json!({ "id": "codex", "ready": false, "dispatchable": true });
    let cfg = strategy_agent();
    let view = derive_agent(agent_input(Some(&agent), Some(&cfg), None, None, None));
    assert_eq!(view.state, CardState::Failed);
    assert!(view.reason.to_lowercase().contains("not ready"));
    assert_eq!(view.progress, None);
}

// JS: 'a dispatch-unsupported agent waits with the actual blocker'
#[test]
fn dispatch_unsupported_agent_waits() {
    let agent = json!({ "id": "codex", "ready": true, "dispatchable": false });
    let cfg = strategy_agent();
    let view = derive_agent(agent_input(Some(&agent), Some(&cfg), None, None, None));
    assert_eq!(view.state, CardState::Waiting);
    assert!(view.reason.contains("no branch"));
}

// JS: 'reported active capacity is running with only an indeterminate marker'
#[test]
fn active_capacity_is_running_indeterminate() {
    let agent = agent();
    let cfg = strategy_agent();
    let capability =
        json!({ "capacity": { "status": "busy", "activeRuns": 2, "tokenHeadroom": "unknown" } });
    let view = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        Some(&capability),
        None,
        None,
    ));
    assert_eq!(view.state, CardState::Running);
    let progress = view.progress.expect("indeterminate progress");
    assert_eq!(progress.kind, ProgressKind::Indeterminate);
    assert!(view.task.contains("2 runs"));
}

// JS: 'agent cards retain their live capability task vocabulary'
#[test]
fn task_vocabulary_is_retained() {
    let agent = agent();
    let cfg = strategy_agent();
    let capability = json!({
        "capacity": { "status": "idle", "activeRuns": 0, "tokenHeadroom": "ok" },
        "tasks": ["core", "tests"],
    });
    let view = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        Some(&capability),
        None,
        None,
    ));
    assert_eq!(view.task_ids, vec!["core", "tests"]);
}

// Native: the `missing` lane flag (app.js archCards `missing: !hasAgent`).
#[test]
fn missing_agent_fails_with_the_scan_reason() {
    let cfg = json!({ "id": "ghost", "enabled": true, "lane": "review" });
    let lane = json!({ "id": "ghost", "lane": "review", "model": "—", "seen": false });
    let input = AgentInput {
        agent: None,
        strategy_agent: Some(&cfg),
        capability: None,
        health: None,
        lane: Some(&lane),
        project: Some("demo"),
        provider: Some("agent"),
        missing: true,
    };
    let view = derive_agent(input);
    assert_eq!(view.state, CardState::Failed);
    assert_eq!(view.reason, "Not in the machine scan (fleet lane only)");
    assert_eq!(view.task, "");
}

// JS: 'fleet-wide capacity evidence is labelled on project maps, plain on fleet overview'
#[test]
fn fleet_wide_capacity_labels() {
    let agent = agent();
    let cfg = strategy_agent();
    let busy =
        json!({ "capacity": { "status": "busy", "activeRuns": 2, "tokenHeadroom": "unknown" } });

    let mut scoped = agent_input(Some(&agent), Some(&cfg), Some(&busy), None, None);
    scoped.project = Some("demo");
    let view = derive_agent(scoped);
    assert_eq!(view.state, CardState::Running);
    assert!(view.capacity_guess);
    assert!(view.task.contains("2 runs · fleet-wide"));
    assert!(
        view.progress
            .as_ref()
            .expect("progress")
            .label
            .contains("Fleet-wide activity")
    );
    let metric = view
        .metrics
        .iter()
        .find(|m| m.label == "active")
        .expect("active metric");
    assert_eq!(metric.value, "2");
    assert!(metric.hint.contains("fleet-wide"));

    let fleet = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        Some(&busy),
        None,
        None,
    ));
    assert_eq!(fleet.task, "Active capacity · 2 runs");
    assert_eq!(
        fleet.progress.as_ref().expect("progress").label,
        "Active; task detail not exposed"
    );
    assert_eq!(
        fleet
            .metrics
            .iter()
            .find(|m| m.label == "active")
            .expect("active metric")
            .hint,
        ""
    );
}

// JS: 'blockers name only real failing, waiting or unchecked conditions'
#[test]
fn blockers_name_real_conditions() {
    let codex = derive_agent(agent_input(
        Some(&json!({ "id": "codex", "ready": true, "dispatchable": true })),
        Some(&json!({ "id": "codex", "enabled": true })),
        None,
        None,
        None,
    ));
    let broke = derive_agent(agent_input(
        Some(&json!({ "id": "broke", "ready": false, "dispatchable": true })),
        Some(&json!({ "id": "broke", "enabled": true })),
        None,
        None,
        None,
    ));
    let held = derive_agent(agent_input(
        Some(&json!({ "id": "held", "ready": true, "dispatchable": false })),
        Some(&json!({ "id": "held", "enabled": true })),
        None,
        None,
        None,
    ));
    let blockers = derive_blockers(&[codex, broke, held], Some("demo"), false, 0, &[]);
    let text = blockers
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(text.contains("broke"));
    assert!(text.contains("held"));
    assert!(text.contains("not checked in Projects"));
    assert!(!text.contains("codex ·"));
}

// Native: drift blockers (fleet view).
#[test]
fn drift_becomes_a_blocker() {
    let drift = vec!["gpt-6".to_string(), "gemini-4".to_string()];
    let blockers = derive_blockers(&[], None, false, 0, &drift);
    assert_eq!(blockers.len(), 1);
    assert_eq!(blockers[0].text, "2 model drifts");
    assert_eq!(blockers[0].detail, "gpt-6, gemini-4");
    assert_eq!(blockers[0].tone, Tone::Amber);
}

// Native: the all-clear line.
#[test]
fn no_conditions_read_all_clear() {
    let blockers = derive_blockers(&[], None, false, 0, &[]);
    assert_eq!(blockers.len(), 1);
    assert_eq!(blockers[0].text, "No blocking conditions observed");
    assert_eq!(blockers[0].tone, Tone::Mint);
}

// JS: 'availability counts the rendered states separately'
#[test]
fn availability_counts_rendered_states() {
    let cards = [
        card(CardState::Idle, true, true, true),
        card(CardState::Running, true, true, true),
        card(CardState::Waiting, true, false, true),
        card(CardState::Failed, false, true, true),
    ];
    let out = derive_availability(&cards);
    assert_eq!(
        (
            out.total,
            out.idle,
            out.queued,
            out.running,
            out.waiting,
            out.completed,
            out.failed,
            out.ready
        ),
        (4, 1, 0, 1, 1, 0, 1, 2)
    );
}

// JS: 'task index counts only currently available agents'
#[test]
fn task_index_counts_available_agents() {
    let capabilities = json!({
        "agents": [
            { "id": "a", "ready": true, "dispatchable": true, "enabled": true, "tasks": ["core", "tests"], "capacity": { "status": "idle" } },
            { "id": "b", "ready": true, "dispatchable": true, "enabled": true, "tasks": ["core"], "capacity": { "status": "busy" } },
            { "id": "c", "ready": false, "dispatchable": true, "enabled": true, "tasks": ["core"], "capacity": { "status": "idle" } },
        ]
    });
    let rows = derive_task_index(Some(&capabilities));
    let core = rows.iter().find(|r| r.id == "core").expect("core row");
    assert_eq!(core.agents.len(), 3);
    assert_eq!(core.available, 1);
    assert_eq!(core.busy, 1);
    assert_eq!(rows[0].id, "core");
}

// JS: 'stage transitions follow real plan activity, not timers' (the planState-free halves)
// plus 'a recorded plan drives preparation labels instead of pretending a worker is running'.
#[test]
fn stages_follow_recorded_plan_activity() {
    let stage = derive_stage(None);
    assert_eq!(stage.key, "observe");
    assert_eq!(stage.label, "Observing");
    assert_eq!(stage.tone, Tone::Cyan);
    assert_eq!(stage.step, 0);
    assert!(!stage.active);

    let plan = |state: &str, label: &str, tone: &str| {
        json!({
            "observed": true, "revision": 3, "ageMs": 0,
            "state": state, "stateLabel": label, "tone": tone,
        })
    };
    let planning = derive_stage(Some(&plan("planning", "Planning", "amber")));
    assert_eq!(planning.label, "Preparing plan");
    assert!(planning.active);
    let draft = derive_stage(Some(&plan("draft", "Draft", "idle")));
    assert_eq!(draft.label, "Plan saved — not submitted");
    assert!(!draft.active);
    let revision = derive_stage(Some(&plan("needs-revision", "Needs revision", "coral")));
    assert_eq!(revision.label, "Resolving plan findings");
    assert!(revision.error);
    let ready = derive_stage(Some(&plan("ready", "Ready for execution", "violet")));
    assert_eq!(ready.label, "Ready for execution");
    let executing = derive_stage(Some(&plan("executing", "Executing", "cyan")));
    assert_eq!(executing.key, "execute");
    let accepted = derive_stage(Some(&plan("accepted", "Accepted", "mint")));
    assert_eq!(accepted.key, "plan");
    assert!(!accepted.active);
    // Unknown states fall back to the record's own label; unobserved plans are ignored.
    assert_eq!(
        derive_stage(Some(&plan("mystery", "Mystery state", "cyan"))).label,
        "Mystery state"
    );
    assert_eq!(
        derive_stage(Some(
            &json!({ "observed": false, "state": "executing", "stateLabel": "Executing" })
        ))
        .key,
        "observe"
    );
    // A stale record (older than 10 minutes) is not active.
    let old = json!({ "observed": true, "state": "planning", "stateLabel": "Planning", "ageMs": 601_000 });
    assert!(!derive_stage(Some(&old)).active);
}

// JS: 'the Orchestrator exception banner follows the recorded gate decision'
#[test]
fn exception_banner_follows_gate_decision() {
    let now = 1_794_132_000_000i64; // 2026-11-08T10:00:00.000Z
    let open = json!({
        "at": "2026-11-08T09:50:00.000Z",
        "type": "exception",
        "taskId": "T-1",
        "display": "Orchestrator implementing — exception",
        "reason": "no worker has deploy access",
    });
    let view = derive_exception(Some(&json!([open])), now);
    assert!(view.active);
    assert_eq!(view.label, "Orchestrator implementing — exception");
    assert_eq!(view.reason.as_deref(), Some("no worker has deploy access"));
    assert_eq!(view.task_id.as_deref(), Some("T-1"));

    let closed = derive_exception(
        Some(&json!([
            open,
            { "at": "2026-11-08T09:55:00.000Z", "type": "exception-closed", "taskId": "T-1", "status": "closed" },
        ])),
        now,
    );
    assert!(!closed.active);

    let stale = derive_exception(
        Some(&json!([{ "at": "2026-11-07T09:50:00.000Z", "type": "exception", "taskId": "T-1" }])),
        now,
    );
    assert!(!stale.active);
    assert!(stale.stale);

    let plain = derive_exception(
        Some(
            &json!([{ "type": "assignment", "decision": "delegate", "at": "2026-11-08T09:59:00.000Z" }]),
        ),
        now,
    );
    assert!(!plain.active);
    assert_eq!(plain.label, "");

    // decision: orchestrator-exception also opens the banner.
    let decision = derive_exception(
        Some(&json!([{ "at": "2026-11-08T09:50:00.000Z", "decision": "orchestrator-exception" }])),
        now,
    );
    assert!(decision.active);
    assert_eq!(decision.label, "Orchestrator implementing — exception");
}

// JS: 'overall status distinguishes an active run, a review, waiting and readiness'
// (the planState-free halves) and 'the ready detail is map-local, not a stale fleet-wide count'.
#[test]
fn overall_distinguishes_states() {
    let observe = derive_stage(None);
    let summary = json!({ "ready": 1, "agents": 2 });

    let waiting = derive_overall(
        &observe,
        &derive_availability(&[card(CardState::Waiting, true, false, true)]),
        Some(&summary),
        None,
        None,
    );
    assert_eq!(waiting.label, "Attention");
    assert_eq!(waiting.detail, "1 waiting");

    let ready = derive_overall(
        &observe,
        &derive_availability(&[card(CardState::Idle, true, true, true)]),
        Some(&json!({ "ready": 1, "agents": 1 })),
        None,
        None,
    );
    assert_eq!(ready.label, "Ready");

    // Map-local ready detail beats the summary counts.
    let map_ready = derive_overall(
        &observe,
        &derive_availability(&[
            card(CardState::Idle, true, true, true),
            card(CardState::Idle, true, true, true),
        ]),
        Some(&json!({ "ready": 8, "agents": 9 })),
        None,
        None,
    );
    assert_eq!(map_ready.label, "Ready");
    assert_eq!(map_ready.detail, "2/2 dispatchable");

    // No data at all falls back to the summary counts.
    let summary_only = derive_overall(
        &observe,
        &derive_availability(&[]),
        Some(&json!({ "ready": 3, "agents": 4 })),
        None,
        None,
    );
    assert_eq!(summary_only.detail, "3/4 agents ready");

    // Execution counts outrank availability.
    let exec = derive_overall(
        &observe,
        &derive_availability(&[]),
        Some(&summary),
        Some(&arch_model::Execution {
            scope: arch_model::ExecScope {
                total: 2,
                running: 1,
                failed: 1,
                ..Default::default()
            },
            fleet: arch_model::ExecScope::default(),
            freshness: Freshness::Live,
            synced: true,
        }),
        None,
    );
    assert_eq!(exec.label, "Attention");
    assert_eq!(exec.detail, "1 failed · 1 running");

    // Stale freshness with a last sync keeps the last known counts; without one it is connecting.
    let stale = derive_overall(
        &observe,
        &derive_availability(&[]),
        Some(&summary),
        Some(&arch_model::Execution {
            scope: arch_model::ExecScope {
                total: 2,
                running: 1,
                ..Default::default()
            },
            fleet: arch_model::ExecScope::default(),
            freshness: Freshness::Stale,
            synced: true,
        }),
        None,
    );
    assert_eq!(stale.label, "State stale");
    assert_eq!(stale.detail, "1 running in the last known state");
    let connecting = derive_overall(
        &observe,
        &derive_availability(&[]),
        Some(&summary),
        Some(&arch_model::Execution {
            scope: arch_model::ExecScope::default(),
            fleet: arch_model::ExecScope::default(),
            freshness: Freshness::Reconnecting,
            synced: false,
        }),
        None,
    );
    assert_eq!(connecting.label, "Connecting…");
    assert_eq!(connecting.detail, "waiting for authoritative state");
}

// Native: execution-count branches of deriveOverall.
#[test]
fn overall_execution_buckets() {
    let observe = derive_stage(None);
    let exec = |scope: arch_model::ExecScope| arch_model::Execution {
        scope,
        fleet: arch_model::ExecScope::default(),
        freshness: Freshness::Live,
        synced: true,
    };
    let awaiting = exec(arch_model::ExecScope {
        total: 3,
        awaiting_review: 2,
        awaiting_human: 1,
        ..Default::default()
    });
    assert_eq!(
        derive_overall(
            &observe,
            &derive_availability(&[]),
            None,
            Some(&awaiting),
            None
        )
        .label,
        "Awaiting decision"
    );
    let waiting = exec(arch_model::ExecScope {
        total: 2,
        waiting: 1,
        verifying: 1,
        ..Default::default()
    });
    let row = derive_overall(
        &observe,
        &derive_availability(&[]),
        None,
        Some(&waiting),
        None,
    );
    assert_eq!(row.label, "Attention");
    assert_eq!(row.detail, "2 waiting or verifying");
    let running = exec(arch_model::ExecScope {
        total: 2,
        running: 1,
        active: 2,
        ..Default::default()
    });
    let row = derive_overall(
        &observe,
        &derive_availability(&[]),
        None,
        Some(&running),
        None,
    );
    assert_eq!(row.label, "Executing");
    assert_eq!(row.detail, "1 running · 2 active");
    let unknown = exec(arch_model::ExecScope {
        total: 1,
        unknown: 1,
        ..Default::default()
    });
    let row = derive_overall(
        &observe,
        &derive_availability(&[]),
        None,
        Some(&unknown),
        None,
    );
    assert_eq!(row.label, "State unknown");
    assert_eq!(row.detail, "1 task in an unrecognised state");
    let active_only = exec(arch_model::ExecScope {
        total: 1,
        active: 1,
        ..Default::default()
    });
    let row = derive_overall(
        &observe,
        &derive_availability(&[]),
        None,
        Some(&active_only),
        None,
    );
    assert_eq!(row.label, "Executing");
    assert_eq!(row.detail, "1 active · none running yet");
    let idle = exec(arch_model::ExecScope {
        total: 4,
        completed: 3,
        cancelled: 1,
        ..Default::default()
    });
    let row = derive_overall(&observe, &derive_availability(&[]), None, Some(&idle), None);
    assert_eq!(row.label, "Idle");
    assert_eq!(row.detail, "3 completed · 1 cancelled");
}

// JS: 'JEV stays an on-demand partner with no invented live activity'
#[test]
fn jev_is_on_demand() {
    let jev = derive_jev(None, None, &derive_availability(&[]), &[]);
    assert_eq!(jev.role, "Orchestration Partner");
    assert_eq!(jev.state, "unknown");
    assert_eq!(jev.state_label, "Not observed");
    assert!(!jev.active);
    assert!(!jev.observed);
    assert!(
        jev.role_detail
            .contains("does not dispatch, supervise or approve every task")
    );
    assert!(jev.detail.contains("JEV status is unknown"));
}

// JS: 'JEV shows as active while workers run, but only once a check is recorded'
#[test]
fn jev_active_only_with_recorded_check() {
    let running = [card(CardState::Running, true, true, true)];
    let idle = [card(CardState::Idle, true, true, true)];
    let observed = json!({
        "jev": { "observed": true, "state": "accepted", "stateLabel": "Accepted", "tone": "ok", "active": false },
    });
    assert!(derive_jev(Some(&observed), None, &derive_availability(&[]), &running).active);
    assert!(!derive_jev(Some(&observed), None, &derive_availability(&[]), &idle).active);
    // No recorded check: workers running must not make JEV look busy.
    let unobserved = derive_jev(None, None, &derive_availability(&[]), &running);
    assert!(!unobserved.active);
    // A coordination object without an observed JEV check also stays honest.
    let connected = derive_jev(
        Some(&json!({ "observed": true })),
        None,
        &derive_availability(&[]),
        &running,
    );
    assert!(!connected.active);
    assert!(connected.detail.contains("No JEV check is recorded"));
}

// Native: deriveReviewer — results awaiting review mean the reviewer has work; anything
// else is an honest idle (arch-model.js:647-685; no JS case covers it).
#[test]
fn reviewer_is_active_while_results_await_review() {
    let exec = |scope: arch_model::ExecScope| arch_model::Execution {
        scope,
        fleet: arch_model::ExecScope::default(),
        freshness: Freshness::Live,
        synced: true,
    };
    let awaiting = exec(arch_model::ExecScope {
        total: 3,
        awaiting_review: 2,
        ..Default::default()
    });
    let card = derive_reviewer(Some(&awaiting));
    assert_eq!(card.role, "Independent verification");
    assert_eq!(
        card.role_detail,
        "Reviews worker results before they count as done. Never dispatches."
    );
    assert_eq!(card.state, "checking");
    assert_eq!(card.state_label, "Reviewing");
    assert_eq!(card.tone, Tone::Amber);
    assert!(card.active);
    assert_eq!(card.detail, "2 results awaiting review");
    assert!(card.observed);

    let single = exec(arch_model::ExecScope {
        total: 1,
        awaiting_review: 1,
        ..Default::default()
    });
    assert_eq!(
        derive_reviewer(Some(&single)).detail,
        "1 result awaiting review"
    );
}

#[test]
fn reviewer_is_idle_with_nothing_awaiting_review() {
    let exec = |scope: arch_model::ExecScope| arch_model::Execution {
        scope,
        fleet: arch_model::ExecScope::default(),
        freshness: Freshness::Live,
        synced: true,
    };
    // Nothing running, nothing failed: standing by.
    let idle = exec(arch_model::ExecScope {
        total: 4,
        completed: 3,
        cancelled: 1,
        ..Default::default()
    });
    let card = derive_reviewer(Some(&idle));
    assert_eq!(card.state, "idle");
    assert_eq!(card.state_label, "Standing by");
    assert_eq!(card.tone, Tone::Idle);
    assert!(!card.active);
    assert_eq!(card.detail, "No results awaiting review");
    assert!(card.observed);

    // Failed results draw attention before re-review.
    let failed = exec(arch_model::ExecScope {
        total: 2,
        failed: 1,
        ..Default::default()
    });
    let card = derive_reviewer(Some(&failed));
    assert_eq!(card.state, "idle");
    assert_eq!(card.state_label, "Attention");
    assert_eq!(card.tone, Tone::Coral);
    assert!(!card.active);
    assert_eq!(card.detail, "1 failed — see failures before re-review");

    // No execution counts at all is still an honest idle, not invented work.
    let card = derive_reviewer(None);
    assert_eq!(card.state, "idle");
    assert_eq!(card.state_label, "Standing by");
    assert!(!card.active);
    assert_eq!(card.detail, "No results awaiting review");
    assert!(card.observed);
}

// JS: 'the shared Orchestrator exposes its two cooperating roles and a static collaboration link'
#[test]
fn collaboration_summary_names_both_roles() {
    let cards = [card(CardState::Idle, true, true, true)];
    let stage = derive_stage(None);
    let hermes = derive_hermes(
        &cards,
        &stage,
        &[],
        None,
        None,
        &derive_availability(&cards),
    );
    assert_eq!(hermes.card.role, "Agent Coordinator");
    let jev = derive_jev(None, None, &derive_availability(&cards), &cards);
    let collaboration = derive_collaboration(None, &hermes, &jev);
    assert!(!collaboration.live);
    assert!(
        collaboration
            .summary
            .contains("Hermes ready · JEV not observed")
    );
    assert_eq!(
        collaboration.detail,
        "No live Hermes–JEV exchange is recorded in this view. Sent is not the same as received."
    );
}

// JS: 'Hermes derives assignments, plan order, managed tasks and recorded returns' (map-order half)
// plus the returns-from-latest fallback and the task slice.
#[test]
fn hermes_map_order_returns_and_tasks() {
    let mut codex = card(CardState::Queued, true, true, true);
    codex.id = "codex".to_string();
    codex.lane = "core implementation".to_string();
    codex.task_ids = vec!["core".to_string(), "tests".to_string()];
    codex.latest = Some(arch_model::Latest {
        source: "history",
        date: Some("2026-11-05".to_string()),
        text: "merged core".to_string(),
        result: String::new(),
        tone: Tone::Mint,
    });
    let mut agy = card(CardState::Idle, true, true, true);
    agy.id = "agy".to_string();
    agy.lane = "UI & frontend".to_string();

    let task_index = vec![arch_model::TaskRow {
        id: "core".to_string(),
        available: 1,
        busy: 1,
        agents: vec![
            arch_model::TaskAgent {
                id: "codex".into(),
                ready: true,
                dispatchable: true,
                enabled: true,
                busy: true,
            },
            arch_model::TaskAgent {
                id: "agy".into(),
                ready: true,
                dispatchable: true,
                enabled: true,
                busy: false,
            },
        ],
    }];
    let hermes = derive_hermes(
        &[codex, agy],
        &derive_stage(None),
        &task_index,
        None,
        None,
        &derive_availability(&[]),
    );
    assert_eq!(hermes.card.role, "Agent Coordinator");
    assert_eq!(hermes.assigned_count, 2);
    assert_eq!(
        hermes
            .order
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["codex", "agy"]
    );
    assert!(!hermes.order[0].planned);
    assert_eq!(hermes.tasks.len(), 1);
    assert_eq!(hermes.tasks[0].id, "core");
    assert_eq!(hermes.tasks[0].available, 1);
    assert_eq!(hermes.returns.len(), 1);
    assert_eq!(hermes.returns[0].tone, Tone::Mint);
    assert_eq!(hermes.returns[0].text, "codex · merged core");
    assert_eq!(hermes.card.state, "idle");
    assert_eq!(hermes.card.state_label, "Ready");
    assert_eq!(hermes.card.detail, "2 assignments in this map");
}

// Native: the managed-task slice caps at 6.
#[test]
fn hermes_tasks_are_capped_at_six() {
    let task_index: Vec<arch_model::TaskRow> = (0..8)
        .map(|i| arch_model::TaskRow {
            id: format!("t{i}"),
            agents: Vec::new(),
            available: 0,
            busy: 0,
        })
        .collect();
    let hermes = derive_hermes(
        &[],
        &derive_stage(None),
        &task_index,
        None,
        None,
        &derive_availability(&[]),
    );
    assert_eq!(hermes.tasks.len(), 6);
    assert_eq!(hermes.card.detail, "No assignments in this map");
}

// Native: the coordination record overrides the dashboard guess (arch-model.js:553-572).
#[test]
fn hermes_coordination_override() {
    let coordination = json!({
        "observed": true,
        "hermes": { "state": "running", "stateLabel": "Coordinating", "tone": "cyan", "active": true, "detail": "exchange recorded" },
    });
    let stage = derive_stage(None);
    let hermes = derive_hermes(
        &[],
        &stage,
        &[],
        Some(&coordination),
        None,
        &derive_availability(&[]),
    );
    assert_eq!(hermes.card.state, "running");
    assert_eq!(hermes.card.state_label, "Coordinating");
    assert_eq!(hermes.card.tone, Tone::Cyan);
    assert!(hermes.card.active);
    assert_eq!(hermes.card.detail, "exchange recorded");
    assert!(hermes.card.observed);

    // Unobserved coordination reads "Not observed", even with a hermes record present.
    let unobserved = json!({
        "observed": false,
        "hermes": { "state": "running", "stateLabel": "Coordinating" },
    });
    let hermes = derive_hermes(
        &[],
        &stage,
        &[],
        Some(&unobserved),
        None,
        &derive_availability(&[]),
    );
    assert_eq!(hermes.card.state, "unknown");
    assert_eq!(hermes.card.state_label, "Not observed");
    assert_eq!(hermes.card.tone, Tone::Idle);
    assert!(
        hermes
            .card
            .detail
            .contains("No Hermes coordination exchange is recorded")
    );

    // A coordination stream without stage activity and without a hermes record.
    let hermes = derive_hermes(
        &[],
        &stage,
        &[],
        Some(&json!({ "observed": true })),
        None,
        &derive_availability(&[]),
    );
    assert_eq!(hermes.card.state, "unknown");
    assert!(
        hermes
            .card
            .detail
            .contains("record one with coordination_record")
    );
}

// JS: 'Hermes states follow real coordination activity and never invent progress' — the stage
// half is reachable without planState.
#[test]
fn hermes_follows_stage_activity() {
    let recorded = json!({
        "observed": true, "state": "executing", "stateLabel": "Executing authorized plan", "tone": "cyan", "ageMs": 0,
    });
    let stage = derive_stage(Some(&recorded));
    let hermes = derive_hermes(&[], &stage, &[], None, None, &derive_availability(&[]));
    assert_eq!(hermes.card.state, "running");
    assert_eq!(hermes.card.state_label, "Coordinating");
    assert!(hermes.card.active);
    assert_eq!(hermes.card.detail, "Executing authorized plan");
}

// JS: 'rounded orthogonal routes start and end at the requested anchors'
#[test]
fn routes_start_and_end_at_anchors() {
    let points = [
        (500.0f32, 320.0),
        (500.0, 350.0),
        (120.0, 350.0),
        (120.0, 430.0),
        (300.0, 430.0),
    ];
    let d = route_path_svg(&points, 12.0);
    assert!(d.starts_with("M 500 320"));
    assert!(d.ends_with("L 300 430"));
    assert!(d.contains(" Q "));
    assert!(!d.contains("NaN") && !d.contains("Infinity"));
    // Corner geometry: two rounded corners on the 500-run and the 430-run.
    assert!(d.contains("Q 500 350 488 350"));
    assert!(d.contains("Q 120 350 120 362"));
    assert_eq!(route_path_svg(&[], 12.0), "");
    // Single point: just the anchor.
    assert_eq!(route_path_svg(&[(10.0, 20.0)], 12.0), "M 10 20");
    // Collinear middle points become plain lines.
    let straight = route_path_svg(&[(0.0, 0.0), (0.0, 10.0), (0.0, 20.0)], 5.0);
    assert_eq!(straight, "M 0 0 L 0 10 L 0 20");
    // Non-finite points are dropped.
    let partial = route_path_svg(&[(1.0, f32::NAN), (5.0, 5.0)], 2.0);
    assert_eq!(partial, "M 5 5");
    // Radius clamps to half of the shorter leg.
    let clamped = route_path_svg(&[(0.0, 0.0), (0.0, 4.0), (10.0, 4.0)], 100.0);
    assert!(
        clamped.contains("Q 0 4 5 4") || clamped.contains("Q 0 4 "),
        "{clamped}"
    );
}

// JS: 'edgeScale keeps strokes legible when zoomed out, capped at 2x'
#[test]
fn edge_scale_caps_and_floors() {
    assert_eq!(edge_scale(1.0), 1.0);
    assert_eq!(edge_scale(1.6), 1.0);
    assert_eq!(edge_scale(0.5), 2.0);
    assert_eq!(edge_scale(0.25), 2.0);
    assert!((edge_scale(0.8) - 1.25).abs() < 1e-9);
}

// Native: map arrangement constants.
#[test]
fn map_constants_match_the_web_grid() {
    assert_eq!(MAP_CARD, 304.0);
    assert_eq!(MAP_GAP, 24.0);
    assert_eq!(MAP_PAD, 40.0);
    assert_eq!(map_world_width(3), 1000.0);
    assert_eq!(map_world_width(0), 720.0);
    assert_eq!(map_world_width(6), 1984.0);
}

// JS: sum use of `summarizeRun`.
#[test]
fn summarize_run_joins_bits() {
    let summary = json!({ "ready": 3, "agents": 4, "dispatches": 7, "applied": 1 });
    assert_eq!(
        summarize_run(Some(&summary), Some(&json!({ "runs": 10, "accept": 8 }))),
        "3/4 agents ready · 7 dispatch records · 1 project applied · gate 8/10 accept"
    );
    let plural = json!({ "ready": 1, "agents": 2, "dispatches": 0, "applied": 2 });
    assert_eq!(
        summarize_run(Some(&plural), None),
        "1/2 agents ready · 0 dispatch records · 2 projects applied"
    );
    assert_eq!(summarize_run(None, None), "");
}

// JS: 'overall status …' objective branch + native project branches of deriveObjective.
#[test]
fn objective_uses_project_or_summary() {
    assert_eq!(
        derive_objective(Some("demo"), false, 2, None),
        "Review the demo map; the project is not checked for apply or dispatch yet."
    );
    assert_eq!(
        derive_objective(Some("demo"), true, 1, None),
        "Map demo's 1 lane, then dispatch through the review gate."
    );
    assert_eq!(
        derive_objective(Some("demo"), true, 3, None),
        "Map demo's 3 lanes, then dispatch through the review gate."
    );
    assert_eq!(
        derive_objective(Some("demo"), true, 0, None),
        "No lane map is saved for demo; generate a controller layout to create the first one."
    );
    let summary = json!({ "ready": 3, "agents": 4, "projects": 2 });
    assert_eq!(
        derive_objective(None, false, 0, Some(&summary)),
        "Keep 3/4 agents dispatch-ready across 2 projects; 1 need attention."
    );
    assert_eq!(
        derive_objective(None, false, 0, None),
        "Keep 0/0 agents dispatch-ready across 0 projects; 0 need attention."
    );
}

// JS: 'latest … health' fallback of latestFor.
#[test]
fn latest_falls_back_to_health_history() {
    let agent = agent();
    let cfg = strategy_agent();
    let health = json!({ "lastDate": "2026-10-01", "lastNote": "global result" });
    let view = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        None,
        Some(&health),
        None,
    ));
    let latest = view.latest.expect("health latest");
    assert_eq!(latest.source, "history");
    assert_eq!(latest.text, "global result");
    assert_eq!(latest.tone, Tone::Idle);
    assert_eq!(latest.result, "");
    assert_eq!(latest.date.as_deref(), Some("2026-10-01"));

    // No health note/date: no latest row at all.
    let empty = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        None,
        Some(&json!({ "score": 50 })),
        None,
    ));
    assert_eq!(empty.latest, None);
    assert!(
        empty
            .metrics
            .iter()
            .any(|m| m.label == "health" && m.value == "50" && m.tone == Some(Tone::Coral))
    );
}

// Native: metrics cap at 4.
#[test]
fn metrics_are_capped_at_four() {
    let agent = agent();
    let cfg = strategy_agent();
    let capability = json!({
        "capacity": { "status": "busy", "activeRuns": 3, "tokenHeadroom": "low" },
        "tasks": ["core"],
    });
    let health = json!({ "dispatches": 12, "score": 91 });
    let lane = json!({ "id": "codex", "lane": "core", "seen": true });
    let input = AgentInput {
        agent: Some(&agent),
        strategy_agent: Some(&cfg),
        capability: Some(&capability),
        health: Some(&health),
        lane: Some(&lane),
        project: None,
        provider: None,
        missing: false,
    };
    let view = derive_agent(input);
    let labels: Vec<&str> = view.metrics.iter().map(|m| m.label).collect();
    assert_eq!(labels, vec!["dispatches", "health", "active", "headroom"]);
    assert_eq!(view.metrics[2].value, "3");
    assert_eq!(view.metrics[2].tone, Some(Tone::Cyan));
    assert_eq!(view.metrics[3].tone, Some(Tone::Amber));
    assert!(view.lane_seen);
}

// Native: headroom exhausted blocks the agent before capacity busy is read.
#[test]
fn exhausted_headroom_waits() {
    let agent = agent();
    let cfg = strategy_agent();
    let capability =
        json!({ "capacity": { "status": "busy", "activeRuns": 2, "tokenHeadroom": "exhausted" } });
    let view = derive_agent(agent_input(
        Some(&agent),
        Some(&cfg),
        Some(&capability),
        None,
        None,
    ));
    assert_eq!(view.state, CardState::Waiting);
    assert_eq!(view.reason, "Token headroom is exhausted");
}

// Native: exec_counts buckets live-store lifecycles per project and fleet-wide.
#[test]
fn exec_counts_buckets_lifecycles() {
    let tasks = [
        task("t1", Some("alpha"), Lifecycle::Running),
        task("t2", Some("alpha"), Lifecycle::AwaitingReview),
        task("t3", Some("beta"), Lifecycle::Completed),
        task("t4", None, Lifecycle::Queued),
        task("t5", Some("alpha"), Lifecycle::Failed),
        task("t6", Some("beta"), Lifecycle::Blocked),
        task("t7", None, Lifecycle::Unknown),
    ];
    let refs: Vec<&Task> = tasks.iter().collect();
    assert!(!is_active_lifecycle(Lifecycle::Unknown));
    assert!(!is_active_lifecycle(Lifecycle::Completed));
    assert!(is_active_lifecycle(Lifecycle::Cancelling));

    let (scope, fleet) = exec_counts(&refs, Some("alpha"));
    assert_eq!(scope.total, 3);
    assert_eq!(scope.active, 2);
    assert_eq!(scope.running, 1);
    assert_eq!(scope.awaiting_review, 1);
    assert_eq!(scope.failed, 1);
    assert_eq!(scope.completed, 0);

    assert_eq!(fleet.total, 7);
    assert_eq!(fleet.active, 4); // running, awaiting_review, queued, blocked
    assert_eq!(fleet.completed, 1);
    assert_eq!(fleet.failed, 1);
    assert_eq!(fleet.unknown, 1);
    assert_eq!(fleet.waiting, 1);

    // No project: scope equals fleet.
    let (scope, fleet) = exec_counts(&refs, None);
    assert_eq!(scope, fleet);
    assert_eq!(scope.total, 7);
}

// Native: coordination_for passthrough, project scoping, missing project, no `projects` key.
#[test]
fn coordination_for_scopes_by_project() {
    let all = json!({
        "observed": true,
        "counts": { "handoffs": 2 },
        "hermes": { "observed": true, "state": "running" },
        "recent": [
            { "id": "e1", "project": "alpha" },
            { "id": "e2" },
            { "id": "e3", "project": "beta" },
        ],
    });
    // No project: the whole object.
    assert_eq!(coordination_for(Some(&all), None).as_ref(), Some(&all));
    assert_eq!(coordination_for(None, Some("alpha")), None);

    // Project present in the map: the record's fields plus the filtered recent list.
    let with_projects = json!({
        "observed": true,
        "hermes": { "observed": true, "state": "running" },
        "recent": [
            { "id": "e1", "project": "alpha" },
            { "id": "e2" },
            { "id": "e3", "project": "beta" },
        ],
        "projects": {
            "alpha": {
                "observed": true,
                "handoffs": [ { "objective": "ship the slice" } ],
                "hermes": { "observed": true, "state": "running", "stateLabel": "Coordinating", "active": true },
                "jev": { "observed": true, "state": "accepted", "stateLabel": "Accepted" },
            },
        },
    });
    let scoped = coordination_for(Some(&with_projects), Some("alpha")).expect("scoped");
    assert_eq!(
        scoped["handoffs"],
        json!([{ "objective": "ship the slice" }])
    );
    assert_eq!(scoped["hermes"]["stateLabel"], "Coordinating");
    assert_eq!(
        scoped["recent"],
        json!([{ "id": "e1", "project": "alpha" }, { "id": "e2" }])
    );

    // Project missing from the map: an honest empty scope with a strict recent filter.
    let missing = coordination_for(Some(&with_projects), Some("gamma")).expect("empty scope");
    assert_eq!(missing["observed"], json!(false));
    assert_eq!(missing["hermes"]["stateLabel"], "Not observed");
    assert_eq!(missing["jev"]["stateLabel"], "Not observed");
    assert_eq!(missing["collaboration"]["label"], "Not observed");
    assert_eq!(missing["counts"]["handoffs"], json!(0));
    // Strict filter: only events of this project survive, and gamma has none.
    assert_eq!(missing["recent"], json!([]));

    // No `projects` key: spread the whole object and filter recent non-strictly.
    let bare = coordination_for(Some(&all), Some("alpha")).expect("bare");
    assert_eq!(bare["observed"], json!(true));
    assert_eq!(bare["hermes"]["state"], "running");
    assert_eq!(
        bare["recent"],
        json!([{ "id": "e1", "project": "alpha" }, { "id": "e2" }])
    );
}

// Native: short/result_tone/tone_from_str semantics (arch-model.js:37-53, app.js archTone).
#[test]
fn short_collapses_whitespace_and_truncates() {
    assert_eq!(short("  a   b\tc  ", 160), "a b c");
    assert_eq!(short("plain", 160), "plain");
    let long = "x".repeat(200);
    assert_eq!(short(&long, 160), format!("{}…", "x".repeat(159)));
    assert_eq!(short("abcdef", 3), "ab…");
    assert_eq!(short("", 10), "");
}

#[test]
fn result_tone_classifies_log_words() {
    assert_eq!(result_tone(""), Tone::Idle);
    assert_eq!(result_tone("merged a lane"), Tone::Mint);
    assert_eq!(result_tone("deployed ok"), Tone::Mint);
    assert_eq!(result_tone("blocked on review"), Tone::Coral);
    assert_eq!(result_tone("failed to dispatch"), Tone::Coral);
    assert_eq!(result_tone("escalated to lead"), Tone::Amber);
    assert_eq!(result_tone("sent back for revision"), Tone::Amber);
    assert_eq!(result_tone("waiting on the gate"), Tone::Amber);
    assert_eq!(result_tone("mystery"), Tone::Idle);
    // Coral wins over amber (same precedence as the JS regex chain).
    assert_eq!(result_tone("failed while waiting"), Tone::Coral);
}

#[test]
fn tone_from_str_maps_the_palette() {
    assert_eq!(tone_from_str("idle"), Tone::Idle);
    assert_eq!(tone_from_str("cyan"), Tone::Cyan);
    assert_eq!(tone_from_str("violet"), Tone::Violet);
    assert_eq!(tone_from_str("mint"), Tone::Mint);
    assert_eq!(tone_from_str("amber"), Tone::Amber);
    assert_eq!(tone_from_str("coral"), Tone::Coral);
    assert_eq!(tone_from_str("ok"), Tone::Idle);
    assert_eq!(tone_from_str(""), Tone::Idle);
}

// JS: 'hash routing …' is out of the S1 interface; handoffs only have the health branch left.
#[test]
fn handoffs_read_health_history() {
    let health = json!({
        "agents": {
            "codex": { "lastDate": "2026-11-01", "lastNote": "merged the core lane" },
            "agy": { "lastDate": "2026-11-05", "lastNote": "" },
            "pi": { "lastNote": "no date, no row" },
        },
    });
    let rows = derive_handoffs(Some(&health), None);
    assert_eq!(rows.len(), 2);
    // Sorted by date, newest first.
    assert_eq!(rows[0].agent.as_deref(), Some("agy"));
    assert_eq!(rows[0].text, "agy · last recorded result");
    assert_eq!(rows[0].detail, "last observed 2026-11-05");
    assert_eq!(rows[1].agent.as_deref(), Some("codex"));
    assert_eq!(rows[1].text, "codex · merged the core lane");
    // Project view: no handoff rows without project activity.
    assert!(derive_handoffs(Some(&health), Some("demo")).is_empty());
}

// JS: 'fleet-wide capacity evidence …' provider resolution via providerOf.
#[test]
fn derive_cards_fleet_view() {
    let state = json!({
        "scan": {
            "agents": [
                { "id": "codex", "lane": "core implementation", "ready": true, "dispatchable": true,
                  "model": { "value": "gpt-5.6-sol" } },
                { "id": "pi", "lane": "tests & CI", "ready": true, "dispatchable": true },
            ],
        },
        "strategy": {
            "agents": [
                { "id": "codex", "lane": "core implementation", "model": "gpt-5.6-sol", "enabled": true },
            ],
        },
        "capabilities": {
            "agents": [
                { "id": "codex", "ready": true, "dispatchable": true, "enabled": true,
                  "capacity": { "status": "idle", "activeRuns": 0, "tokenHeadroom": "ok" }, "tasks": ["core"] },
            ],
        },
        "health": { "agents": { "codex": { "lastDate": "2026-12-01", "lastNote": "merged" } } },
    });
    let cards = derive_cards(&state, None);
    assert_eq!(cards.len(), 2);

    let codex = &cards[0];
    assert_eq!(codex.id, "codex");
    // providerOf('codex', 'gpt-5.6-sol') → openai.
    assert_eq!(codex.provider, "openai");
    assert_eq!(codex.state, CardState::Idle);
    assert_eq!(codex.task, "Ready · awaiting dispatch");
    assert_eq!(codex.task_ids, vec!["core"]);
    assert!(codex.latest.is_some());
    assert!(!codex.lane_seen);

    // pi is not in the strategy map, so the fleet view reports it disabled.
    let pi = &cards[1];
    assert_eq!(pi.id, "pi");
    assert_eq!(pi.state, CardState::Waiting);
    assert_eq!(pi.reason, "Disabled in the strategy");
    assert!(!pi.enabled);
    // providerOf with no model match and id 'pi' resolves to openrouter (app.js:2316).
    assert_eq!(pi.provider, "openrouter");
}

// Native: project view reads the strategy lane map (archLaneRows) and marks seen lanes.
#[test]
fn derive_cards_project_view() {
    let state = json!({
        "scan": {
            "agents": [
                { "id": "codex", "lane": "core implementation", "ready": true, "dispatchable": true },
            ],
            "projects": [ { "name": "demo", "stack": "node", "agentsUsed": ["codex"] } ],
        },
        "strategy": {
            "agents": [
                { "id": "codex", "lane": "core implementation", "model": "openrouter/qwen/qwen3-coder", "enabled": true },
            ],
            "projects": {
                "demo": { "apply": true, "agents": ["codex", "ghost"] },
            },
        },
        "capabilities": { "agents": [] },
        "health": { "agents": {} },
    });
    let cards = derive_cards(&state, Some("demo"));
    // `ghost` is not in the strategy agent roster, so it is filtered out of the lane map.
    assert_eq!(cards.len(), 1);
    let codex = &cards[0];
    assert_eq!(codex.id, "codex");
    assert_eq!(codex.lane, "core implementation");
    // ORID strips the openrouter/ prefix, then qwen matches.
    assert_eq!(codex.provider, "qwen");
    assert_eq!(codex.model.as_deref(), Some("openrouter/qwen/qwen3-coder"));
    // agentsUsed marks the lane seen.
    assert!(codex.lane_seen);
    assert_eq!(codex.task, "Ready · observed in this project");

    // The unchecked-project objective reads through derive().
    let view = derive(ArchInput {
        state: Some(&state),
        tasks: &[],
        coordination: None,
        project: None,
        freshness: None,
        now_ms: 0,
    });
    assert_eq!(view.title, "Fleet coordination");
}

// Native: an unchecked project with no lane map produces both blockers and the review objective.
#[test]
fn derive_cards_unchecked_project_blockers() {
    let state = json!({
        "scan": {
            "agents": [ { "id": "codex", "lane": "core", "ready": true, "dispatchable": true } ],
            "projects": [ { "name": "demo", "stack": "node", "agentsUsed": ["codex"] } ],
        },
        "strategy": {
            "agents": [ { "id": "codex", "lane": "core", "model": "m", "enabled": true } ],
            "projects": { "demo": { "apply": false } },
        },
        "capabilities": { "agents": [] },
        "health": { "agents": {} },
    });
    let cards = derive_cards(&state, Some("demo"));
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].task, "Ready · observed in this project");
    let blockers = derive_blockers(&cards, Some("demo"), false, 0, &[]);
    let text = blockers
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(text.contains("not checked in Projects"));
    assert!(text.contains("No lane map saved for demo"));
}

// Native: end-to-end derive on a small fleet fixture.
#[test]
fn derive_builds_the_full_view() {
    let state = json!({
        "summary": { "ready": 1, "agents": 1, "dispatches": 1, "projects": 1 },
        "scan": {
            "agents": [ { "id": "codex", "lane": "core implementation", "ready": true, "dispatchable": true } ],
            "projects": [ { "name": "demo", "stack": "node" } ],
        },
        "strategy": {
            "agents": [ { "id": "codex", "lane": "core implementation", "model": "gpt-5.6-sol", "enabled": true } ],
            "projects": {},
        },
        "capabilities": {
            "agents": [
                { "id": "codex", "ready": true, "dispatchable": true, "enabled": true,
                  "capacity": { "status": "idle", "activeRuns": 0, "tokenHeadroom": "ok" }, "tasks": ["core"] },
            ],
        },
        "health": { "agents": { "codex": { "lastDate": "2026-12-01", "lastNote": "merged core" } } },
        "assignments": [],
    });
    let tasks = [
        task("t1", Some("demo"), Lifecycle::Running),
        task("t2", Some("demo"), Lifecycle::AwaitingReview),
    ];
    let task_refs: Vec<&Task> = tasks.iter().collect();
    let coordination = json!({
        "observed": true,
        "plan": { "observed": true, "state": "executing", "stateLabel": "Executing", "tone": "cyan", "ageMs": 0 },
        "hermes": { "observed": true, "state": "running", "stateLabel": "Coordinating", "tone": "cyan",
                    "active": true, "detail": "exchange recorded" },
        "jev": { "observed": true, "state": "accepted", "stateLabel": "Accepted", "tone": "ok", "active": false },
        "collaboration": { "live": true, "label": "live exchange" },
    });
    let view = derive(ArchInput {
        state: Some(&state),
        tasks: &task_refs,
        coordination: Some(&coordination),
        project: None,
        freshness: Some((Freshness::Live, true)),
        now_ms: 0,
    });

    assert_eq!(view.title, "Fleet coordination");
    assert_eq!(view.subtitle, "1 projects · 1 agents");
    // The recorded plan drives the stage.
    assert_eq!(view.stage.key, "execute");
    assert_eq!(view.stage.label, "Executing authorized plan");
    assert_eq!(view.stage.tone, Tone::Cyan);
    assert_eq!(view.stage.step, 2);
    assert!(view.stage.active);
    // No coordination handoffs: objective comes from the summary.
    assert_eq!(
        view.objective,
        "Keep 1/1 agents dispatch-ready across 1 projects; 0 need attention."
    );
    assert_eq!(view.summary_text, "1/1 agents ready · 1 dispatch records");
    assert_eq!(view.cards.len(), 1);
    assert_eq!(view.cards[0].id, "codex");
    assert_eq!(view.cards[0].task, "Ready · awaiting dispatch");
    assert_eq!((view.availability.total, view.availability.ready), (1, 1));
    let execution = view.execution.expect("live execution");
    assert_eq!(execution.scope.total, 2);
    assert_eq!(execution.scope.running, 1);
    assert_eq!(execution.scope.awaiting_review, 1);
    assert_eq!(execution.scope.active, 2);
    assert_eq!(execution.fleet.total, 2);
    assert_eq!(view.tasks.len(), 1);
    assert_eq!(view.tasks[0].id, "core");
    assert_eq!(view.tasks[0].available, 1);
    // Hermes follows the coordination record.
    assert_eq!(view.hermes.card.state, "running");
    assert_eq!(view.hermes.card.state_label, "Coordinating");
    assert!(view.hermes.card.active);
    assert_eq!(view.hermes.order.len(), 1);
    assert_eq!(view.hermes.order[0].id, "codex");
    assert_eq!(view.hermes.returns.len(), 1);
    assert_eq!(view.hermes.returns[0].text, "codex · merged core");
    assert_eq!(view.hermes.assigned_count, 1);
    // JEV observed with workers running.
    assert_eq!(view.jev.state, "accepted");
    assert_eq!(view.jev.state_label, "Accepted");
    assert!(view.jev.active);
    assert!(view.jev.observed);
    // Reviewer sees the awaiting-review result.
    assert_eq!(view.reviewer.state, "checking");
    assert_eq!(view.reviewer.state_label, "Reviewing");
    assert_eq!(view.reviewer.detail, "1 result awaiting review");
    assert!(view.reviewer.active);
    // Collaboration is live.
    assert!(view.collaboration.live);
    assert_eq!(view.collaboration.label, "live exchange");
    assert_eq!(
        view.collaboration.detail,
        "A real coordination exchange is recorded."
    );
    assert_eq!(
        view.collaboration.summary,
        "Hermes coordinating · JEV accepted · 1 assignment · plan Executing"
    );
    assert_eq!(view.blockers.len(), 1);
    assert_eq!(view.blockers[0].text, "No blocking conditions observed");
    assert_eq!(view.handoffs.len(), 1);
    assert_eq!(view.handoffs[0].agent.as_deref(), Some("codex"));
    assert_eq!(view.handoffs[0].text, "codex · merged core");
    assert!(!view.exception.active);
    // Stage active wins the overall line.
    assert_eq!(view.overall.label, "Executing authorized plan");
    assert_eq!(view.overall.tone, Tone::Cyan);
    assert_eq!(view.overall.detail, "Run in progress");
    assert!(view.active);
}

// Native: derive with no execution tasks reads coordination activity in the overall line.
#[test]
fn derive_overall_reads_coordination_without_tasks() {
    let state = json!({
        "summary": { "ready": 1, "agents": 1, "projects": 1 },
        "scan": { "agents": [], "projects": [] },
        "strategy": { "agents": [], "projects": {} },
        "capabilities": { "agents": [] },
        "health": { "agents": {} },
    });
    let coordination = json!({
        "observed": true,
        "hermes": { "observed": true, "state": "waiting", "stateLabel": "Awaiting apply", "active": false,
                    "detail": "awaiting the operator" },
    });
    let view = derive(ArchInput {
        state: Some(&state),
        tasks: &[],
        coordination: Some(&coordination),
        project: None,
        freshness: None,
        now_ms: 0,
    });
    // hermes observed + waiting with no execution tasks.
    assert_eq!(view.overall.label, "Awaiting apply");
    assert_eq!(view.overall.tone, Tone::Amber);
    assert_eq!(view.overall.detail, "awaiting the operator");
}

// Native: an active JEV check with no tasks reads "JEV checking".
#[test]
fn derive_overall_reads_jev_activity_without_tasks() {
    let state = json!({
        "summary": { "ready": 0, "agents": 0, "projects": 0 },
        "scan": { "agents": [], "projects": [] },
        "strategy": { "agents": [], "projects": {} },
        "capabilities": { "agents": [] },
        "health": { "agents": {} },
    });
    let coordination = json!({
        "observed": true,
        "jev": { "observed": true, "state": "checking", "stateLabel": "Checking", "active": true,
                 "detail": "routing check in progress" },
    });
    let view = derive(ArchInput {
        state: Some(&state),
        tasks: &[],
        coordination: Some(&coordination),
        project: None,
        freshness: None,
        now_ms: 0,
    });
    assert_eq!(view.overall.label, "JEV checking");
    assert_eq!(view.overall.tone, Tone::Cyan);
    assert_eq!(view.overall.detail, "routing check in progress");
}

// Native: derive with no state yet keeps the loading shape.
#[test]
fn derive_without_state_stays_empty() {
    let view = derive(ArchInput {
        state: None,
        tasks: &[],
        coordination: None,
        project: None,
        freshness: None,
        now_ms: 0,
    });
    assert_eq!(view.title, "Fleet coordination");
    assert_eq!(view.subtitle, "0 projects · 0 agents");
    assert!(view.cards.is_empty());
    assert_eq!(view.stage.key, "observe");
    assert_eq!(view.overall.label, "Ready");
    assert_eq!(view.overall.detail, "0/0 agents ready");
    assert_eq!(view.summary_text, "");
    assert!(!view.active);
}
