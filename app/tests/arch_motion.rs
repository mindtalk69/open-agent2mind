//! Rust port of agent2mind `test/arch-motion.test.mjs` (plan S3a).
//!
//! Skipped JS cases (DOM, app.js/style.css greps, GSAP detection — none apply to a
//! GPUI-free pure model):
//! - `sender and recipient identity colors are accepted without a DOM`
//! - `dispatch, result and collab sequences carry sender and recipient accents`
//! - `one managed timeline per working panel with visibility reconciliation`
//! - `anime.js stays on decorative fleet polish and never touches panel activity`
//! - `gsap detection requires core timeline support, never plugins`

#[path = "../src/arch_model.rs"]
mod arch_model;
#[path = "../src/arch_motion.rs"]
mod arch_motion;

use a2m_api::{Lifecycle, Task, TaskReview};
use arch_model::RouteSeg;
use arch_motion::*;

fn fx(kind: &str) -> Fx {
    Fx {
        kind: kind.to_owned(),
        ..Fx::default()
    }
}

/// One live-feed task (`taskBase`) with the fields `effects_for` reads.
fn task(id: &str, agent: &str, lifecycle: Lifecycle) -> Task {
    Task {
        id: id.to_owned(),
        source_kind: "dispatch".to_owned(),
        project: Some("proj".to_owned()),
        project_scope: None,
        run_id: None,
        worktree: None,
        agent: Some(agent.to_owned()),
        label: String::new(),
        task_type: None,
        category: None,
        lifecycle,
        state: String::new(),
        stage_label: String::new(),
        stage_tone: String::new(),
        active: false,
        terminal: false,
        accepted: false,
        verification: "none".to_owned(),
        review: TaskReview {
            state: "none".to_owned(),
            required: false,
            extra: Default::default(),
        },
        attempt: 1,
        attempt_id: format!("{id}#1"),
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
        extra: Default::default(),
    }
}

fn carried_fx(kind: &str, task: &Task) -> Fx {
    Fx {
        kind: kind.to_owned(),
        agent: task.agent.clone(),
        task_id: Some(task.id.clone()),
        ..Fx::default()
    }
}

#[test]
fn effects_for_assigns_when_a_task_confirms_running() {
    let running = task("t-1", "codex", Lifecycle::Running);
    let expected = vec![carried_fx("assign", &running)];
    // old = None (a task may appear already running) and every pre-running
    // lifecycle confirm running; only a confirmed run sends a packet.
    assert_eq!(effects_for(None, &running), expected);
    for before in [
        Lifecycle::Queued,
        Lifecycle::VerifyingAssignment,
        Lifecycle::Dispatching,
    ] {
        assert_eq!(
            effects_for(Some(&task("t-1", "codex", before)), &running),
            expected,
            "before={before:?}"
        );
    }
}

#[test]
fn effects_for_sends_nothing_for_dispatch_requests_and_other_quiets() {
    let before = task("t-1", "codex", Lifecycle::Running);
    for after in [
        Lifecycle::Dispatching,
        Lifecycle::Cancelling,
        Lifecycle::Cancelled,
        Lifecycle::VerifyingAssignment,
        Lifecycle::Blocked,
    ] {
        assert!(
            effects_for(Some(&before), &task("t-1", "codex", after)).is_empty(),
            "Running → {after:?}"
        );
    }
    assert!(
        effects_for(
            Some(&task("t-1", "codex", Lifecycle::Queued)),
            &task("t-1", "codex", Lifecycle::Dispatching)
        )
        .is_empty()
    );
}

#[test]
fn effects_for_returns_the_turn_only_for_interactive_sessions() {
    let running = task("t-1", "codex", Lifecycle::Running);
    let mut session_waiting = task("t-1", "codex", Lifecycle::Waiting);
    session_waiting.source_kind = "session".to_owned();
    assert_eq!(
        effects_for(Some(&running), &session_waiting),
        vec![carried_fx("return", &session_waiting)]
    );
    // Non-session (dispatch) work back at its prompt is not a return, and a
    // waiting task only returns from Running.
    assert!(effects_for(Some(&running), &task("t-1", "codex", Lifecycle::Waiting)).is_empty());
    assert!(
        effects_for(
            Some(&task("t-1", "codex", Lifecycle::Dispatching)),
            &session_waiting
        )
        .is_empty()
    );
}

#[test]
fn effects_for_reports_terminal_transitions() {
    let running = task("t-1", "codex", Lifecycle::Running);
    let completed = task("t-1", "codex", Lifecycle::Completed);
    assert_eq!(
        effects_for(Some(&running), &completed),
        vec![
            carried_fx("return", &completed),
            carried_fx("complete", &completed)
        ]
    );
    let failed = task("t-1", "codex", Lifecycle::Failed);
    assert_eq!(
        effects_for(Some(&running), &failed),
        vec![carried_fx("return", &failed), carried_fx("fail", &failed)]
    );
}

#[test]
fn effects_for_reports_gate_transitions() {
    let running = task("t-1", "codex", Lifecycle::Running);
    for after in [
        Lifecycle::Verifying,
        Lifecycle::AwaitingReview,
        Lifecycle::AwaitingOrchestrator,
        Lifecycle::AwaitingHuman,
    ] {
        let next = task("t-1", "codex", after);
        assert_eq!(
            effects_for(Some(&running), &next),
            vec![carried_fx("gate", &next)],
            "Running → {after:?}"
        );
    }
}

#[test]
fn effects_for_same_lifecycle_is_news_only_for_a_verification_change() {
    let verifying = task("t-1", "codex", Lifecycle::Verifying);
    let mut verifying_pending = verifying.clone();
    verifying_pending.verification = "pending".to_owned();
    assert_eq!(
        effects_for(Some(&verifying), &verifying_pending),
        vec![carried_fx("verify", &verifying_pending)]
    );
    // Same lifecycle without a verification change, and a verification change
    // outside Verifying, are never news.
    assert!(effects_for(Some(&verifying), &verifying).is_empty());
    let mut queued_pending = task("t-1", "codex", Lifecycle::Queued);
    queued_pending.verification = "pending".to_owned();
    assert!(
        effects_for(
            Some(&task("t-1", "codex", Lifecycle::Queued)),
            &queued_pending
        )
        .is_empty()
    );
    let running = task("t-1", "codex", Lifecycle::Running);
    assert!(effects_for(Some(&running), &running).is_empty());
}

#[test]
fn effects_for_carries_agent_and_task_id_from_next() {
    let next = task("t-2", "agy", Lifecycle::Running);
    assert_eq!(
        effects_for(None, &next),
        vec![Fx {
            agent: Some("agy".to_owned()),
            task_id: Some("t-2".to_owned()),
            ..fx("assign")
        }]
    );
    // No agent on the task → the effect carries no agent either.
    let mut unowned = task("t-3", "codex", Lifecycle::Running);
    unowned.agent = None;
    assert_eq!(
        effects_for(None, &unowned),
        vec![Fx {
            agent: None,
            task_id: Some("t-3".to_owned()),
            ..fx("assign")
        }]
    );
}

fn req(edge_key: &str, label: &str) -> SendRequest {
    SendRequest {
        edge_key: edge_key.to_owned(),
        label: label.to_owned(),
        // 80 px keeps packetDuration at the 1000 ms floor for exact phase checks.
        route_len: 80.0,
        reverse: false,
        motion: true,
    }
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn packet_duration_stays_within_bounds_and_grows_with_length() {
    for length in [0.0, -5.0, f32::NAN, f32::INFINITY, 80.0] {
        assert_eq!(packet_duration(length), PACKET_MIN_MS, "len={length}");
    }
    let mid = packet_duration(400.0);
    assert!(mid > PACKET_MIN_MS && mid < PACKET_MAX_MS, "mid={mid}");
    assert_eq!(packet_duration(5000.0), PACKET_MAX_MS);
    assert!(packet_duration(600.0) >= packet_duration(300.0));
}

#[test]
fn activity_mapping_covers_every_execution_state_without_fake_progress() {
    let cases = [
        ("running", Activity::Working),
        ("assigned", Activity::Queued),
        ("queued", Activity::Queued),
        ("waiting", Activity::Waiting),
        ("cancelling", Activity::Cancelling),
        ("completed", Activity::Completed),
        ("failed", Activity::Failed),
        ("cancelled", Activity::Cancelled),
    ];
    for (state, expected) in cases {
        assert_eq!(
            activity_for_task(Some(state), Connection::Connected),
            expected,
            "state={state}"
        );
    }
    assert_eq!(
        activity_for_task(None, Connection::Connected),
        Activity::Idle
    );
    assert_eq!(
        activity_for_task(Some("bogus"), Connection::Connected),
        Activity::Idle
    );
    assert_eq!(
        activity_for_task(Some(""), Connection::Connected),
        Activity::Idle
    );

    let labels = [
        (Activity::Idle, "Idle"),
        (Activity::Queued, "Queued"),
        (Activity::Working, "Working"),
        (Activity::Waiting, "Waiting"),
        (Activity::Cancelling, "Cancelling"),
        (Activity::Completed, "Completed"),
        (Activity::Failed, "Failed"),
        (Activity::Cancelled, "Cancelled"),
        (Activity::Unknown, "State unknown"),
    ];
    for (activity, label) in labels {
        assert_eq!(activity.label(), label);
    }
}

#[test]
fn disconnected_backends_report_unknown_instead_of_endless_working() {
    for connection in [Connection::Disconnected, Connection::Unavailable] {
        for state in ["assigned", "running", "waiting", "cancelling"] {
            assert_eq!(
                activity_for_task(Some(state), connection),
                Activity::Unknown,
                "state={state}"
            );
        }
        assert_eq!(
            activity_for_task(Some("completed"), connection),
            Activity::Completed
        );
        assert_eq!(
            activity_for_task(Some("failed"), connection),
            Activity::Failed
        );
        assert_eq!(
            activity_for_task(Some("cancelled"), connection),
            Activity::Cancelled
        );
        assert_eq!(
            activity_for_task(Some("queued"), connection),
            Activity::Queued
        );
    }
    assert_eq!(Activity::Unknown.label(), "State unknown");
}

#[test]
fn compact_packet_labels_stay_short() {
    assert_eq!(label_for_fx(None), "");
    assert_eq!(label_for_fx(Some(&fx(""))), "");
    assert_eq!(label_for_fx(Some(&fx("objective"))), "Objective");
    assert_eq!(
        label_for_fx(Some(&Fx {
            to: Some("hermes".into()),
            ..fx("orchestrator-dispatch")
        })),
        "Objective"
    );
    assert_eq!(
        label_for_fx(Some(&Fx {
            to: Some("jev".into()),
            ..fx("orchestrator-dispatch")
        })),
        "Context"
    );
    assert_eq!(
        label_for_fx(Some(&Fx {
            from: Some("hermes".into()),
            ..fx("collab")
        })),
        "Routing check"
    );
    assert_eq!(
        label_for_fx(Some(&Fx {
            from: Some("jev".into()),
            ..fx("collab")
        })),
        "Decision"
    );
    assert_eq!(
        label_for_fx(Some(&Fx {
            agent: Some("x".into()),
            ..fx("assign")
        })),
        "Assigning task"
    );
    assert_eq!(
        label_for_fx(Some(&Fx {
            agent: Some("x".into()),
            retry: true,
            ..fx("assign")
        })),
        "Reassigning"
    );
    assert_eq!(label_for_fx(Some(&fx("return"))), "Result");
    assert_eq!(label_for_fx(Some(&fx("handoff"))), "Handoff");
    assert_eq!(label_for_fx(Some(&fx("tool"))), "Tool");
    assert_eq!(label_for_fx(Some(&fx("output"))), "");
}

#[test]
fn burst_keys_distinguish_directions_and_agents() {
    assert_eq!(coalesce_key(None), "");
    assert_eq!(coalesce_key(Some(&Fx::default())), "");
    assert_eq!(coalesce_key(Some(&fx("objective"))), "objective");
    assert_eq!(coalesce_key(Some(&fx("output"))), "output");
    assert_eq!(
        coalesce_key(Some(&Fx {
            from: Some("hermes".into()),
            to: Some("jev".into()),
            ..fx("collab")
        })),
        "collab:hermes>jev"
    );
    assert_eq!(
        coalesce_key(Some(&Fx {
            from: Some("jev".into()),
            to: Some("hermes".into()),
            ..fx("collab")
        })),
        "collab:jev>hermes"
    );
    assert_eq!(
        coalesce_key(Some(&Fx {
            to: Some("jev".into()),
            ..fx("orchestrator-dispatch")
        })),
        "orch:jev"
    );
    assert_eq!(coalesce_key(Some(&fx("orchestrator-dispatch"))), "orch:");
    assert_eq!(
        coalesce_key(Some(&Fx {
            agent: Some("sim-a".into()),
            ..fx("assign")
        })),
        "assign:sim-a"
    );
    assert_eq!(
        coalesce_key(Some(&Fx {
            agent: Some("sim-a".into()),
            ..fx("return")
        })),
        "return:sim-a"
    );
    for kind in ["assign", "return", "complete", "fail", "tool", "handoff"] {
        assert_eq!(
            coalesce_key(Some(&Fx {
                task_id: Some("t-1".into()),
                ..fx(kind)
            })),
            format!("{kind}:t-1")
        );
    }
}

#[test]
fn packet_label_appends_only_burst_counts_above_one() {
    assert_eq!(packet_label("", 3), "");
    assert_eq!(packet_label("Result", 0), "Result");
    assert_eq!(packet_label("Result", 1), "Result");
    assert_eq!(packet_label("Result", 2), "Result ×2");
    assert_eq!(packet_label("Result", 3), "Result ×3");
}

#[test]
fn motion_budgets_are_restrained() {
    assert_eq!(PACKET_MIN_MS, 1000.0);
    assert_eq!(PACKET_MAX_MS, 1500.0);
    const { assert!(SENDER_MS >= 250.0 && SENDER_MS <= 400.0) };
    const { assert!(RECIPIENT_MS >= 500.0 && RECIPIENT_MS <= 800.0) };
    const { assert!(SETTLE_MS >= 900.0 && SETTLE_MS <= 1300.0) };
    assert_eq!(BURST_WINDOW_MS, 350.0);
    assert_eq!(MAX_PACKETS_TOTAL, 12);
    assert_eq!(MAX_PACKETS_PER_EDGE, 2);
    assert_eq!(GHOSTS, 5);
    assert_eq!(GHOST_STEP, 0.022);
    assert_eq!(TRAIL_STEP, 0.07);
    assert_eq!(FADE_MS, 160.0);
}

#[test]
fn power1_in_out_easing_is_symmetric_and_clamped() {
    assert_close(ease_power1_in_out(0.0), 0.0);
    assert_close(ease_power1_in_out(0.5), 0.5);
    assert_close(ease_power1_in_out(1.0), 1.0);
    assert_close(ease_power1_in_out(0.25), 0.125);
    assert_close(ease_power1_in_out(0.75), 0.875);
    assert_close(ease_power1_in_out(-2.0), 0.0);
    assert_close(ease_power1_in_out(3.0), 1.0);
}

fn straight_route() -> Vec<RouteSeg> {
    vec![RouteSeg::Move(0.0, 0.0), RouteSeg::Line(100.0, 0.0)]
}

fn high_sample_quad_length(start: (f64, f64), control: (f64, f64), end: (f64, f64)) -> f64 {
    const SAMPLES: usize = 4096;
    let point = |t: f64| {
        let u = 1.0 - t;
        (
            u * u * start.0 + 2.0 * u * t * control.0 + t * t * end.0,
            u * u * start.1 + 2.0 * u * t * control.1 + t * t * end.1,
        )
    };
    let mut previous = start;
    let mut total = 0.0;
    for i in 1..=SAMPLES {
        let sampled = point(i as f64 / SAMPLES as f64);
        total += ((sampled.0 - previous.0).powi(2) + (sampled.1 - previous.1).powi(2)).sqrt();
        previous = sampled;
    }
    total
}

#[test]
fn route_length_and_point_at_follow_the_segments() {
    let straight = straight_route();
    assert_eq!(route_length(&straight), 100.0);
    assert_eq!(point_at(&straight, 0.0), Some((0.0, 0.0)));
    assert_eq!(point_at(&straight, 0.5), Some((50.0, 0.0)));
    assert_eq!(point_at(&straight, 1.0), Some((100.0, 0.0)));
    assert_eq!(point_at(&straight, -3.0), Some((0.0, 0.0)));
    assert_eq!(point_at(&straight, 7.0), Some((100.0, 0.0)));
    assert_eq!(point_at(&[], 0.5), None);
    assert_eq!(route_length(&[]), 0.0);

    let corner = vec![
        RouteSeg::Move(0.0, 0.0),
        RouteSeg::Quad((50.0, 100.0), (100.0, 0.0)),
    ];
    let length = route_length(&corner);
    let reference = high_sample_quad_length((0.0, 0.0), (50.0, 100.0), (100.0, 0.0));
    assert!(
        ((length as f64) - reference).abs() / reference < 0.01,
        "length={length}, reference={reference}"
    );
    let (x0, y0) = point_at(&corner, 0.0).unwrap();
    assert_close(x0, 0.0);
    assert_close(y0, 0.0);
    let (xm, _) = point_at(&corner, 0.5).unwrap();
    assert_close(xm, 50.0);
    let (x1, y1) = point_at(&corner, 1.0).unwrap();
    assert_close(x1, 100.0);
    assert_close(y1, 0.0);
}

#[test]
fn point_at_len_matches_point_at() {
    for route in [
        straight_route(),
        vec![
            RouteSeg::Move(0.0, 0.0),
            RouteSeg::Quad((50.0, 100.0), (100.0, 0.0)),
        ],
    ] {
        let length = route_length(&route);
        for q in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(
                point_at_len(&route, length, q),
                point_at(&route, q),
                "q={q}"
            );
        }
    }
}

#[test]
fn burst_within_the_window_uses_one_label_and_a_new_window_resets() {
    let mut controller = MotionController::new();
    assert!(matches!(
        controller.send(req("e", "Label"), 0.0),
        SendOutcome::Packet(_)
    ));
    assert!(matches!(
        controller.send(req("e", "Label"), 100.0),
        SendOutcome::Packet(_)
    ));
    let frames = controller.frame(400.0);
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().any(|frame| frame.label == "Label ×2"));
    assert!(frames.iter().any(|frame| frame.label == "Label"));

    // Both budgets are free after 1520 / 1620 ms; the second send's burst window ended at 450 ms.
    let id = match controller.send(req("e", "Label"), 1700.0) {
        SendOutcome::Packet(id) => id,
        other => panic!("expected a packet, got {other:?}"),
    };
    let frame = controller
        .frame(2000.0)
        .into_iter()
        .find(|frame| frame.id == id)
        .unwrap();
    assert_eq!(frame.label, "Label");
}

#[test]
fn total_and_per_edge_budgets_fall_back_to_static_sender_ack() {
    let mut controller = MotionController::new();
    for i in 0..MAX_PACKETS_TOTAL {
        let key = format!("edge-{i}");
        assert!(
            matches!(
                controller.send(req(&key, "Result"), 0.0),
                SendOutcome::Packet(_)
            ),
            "packet {i}"
        );
    }
    assert_eq!(
        controller.send(req("edge-12", "Result"), 0.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );

    let mut controller = MotionController::new();
    assert!(matches!(
        controller.send(req("edge", "Result"), 0.0),
        SendOutcome::Packet(_)
    ));
    assert!(matches!(
        controller.send(req("edge", "Result"), 0.0),
        SendOutcome::Packet(_)
    ));
    assert_eq!(
        controller.send(req("edge", "Result"), 0.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
}

#[test]
fn motion_off_and_zero_length_routes_are_static() {
    let mut controller = MotionController::new();
    let mut request = req("e", "Result");
    request.motion = false;
    assert_eq!(
        controller.send(request, 0.0),
        SendOutcome::Static {
            ack_after_ms: 120.0
        }
    );
    assert!(!controller.is_animating());
    let mut request = req("e", "Result");
    request.route_len = 0.0;
    assert_eq!(
        controller.send(request, 0.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
    assert_eq!(controller.live_count(), 0);
}

#[test]
fn packet_lifecycle_walks_sender_travel_recipient_then_disappears() {
    let mut controller = MotionController::new();
    let id = match controller.send(req("e", "Result"), 0.0) {
        SendOutcome::Packet(id) => id,
        other => panic!("expected a packet, got {other:?}"),
    };
    let duration = packet_duration(80.0);
    let land_at = SENDER_MS + duration;
    let mut at = |now_ms: f64| {
        controller
            .frame(now_ms)
            .into_iter()
            .find(|frame| frame.id == id)
            .unwrap()
    };

    assert_eq!(at(0.0).phase, PacketPhase::Sender);
    assert_eq!(at(SENDER_MS - 1.0).phase, PacketPhase::Sender);
    let travel = at(SENDER_MS);
    assert_eq!(travel.phase, PacketPhase::Travel);
    assert_close(travel.head, 0.0);
    assert_close(travel.opacity, 1.0);

    let mid = at(SENDER_MS + duration / 2.0);
    assert_eq!(mid.phase, PacketPhase::Travel);
    assert_close(mid.head, 0.5);
    assert_close(mid.opacity, 1.0);

    let landed = at(land_at);
    assert_eq!(landed.phase, PacketPhase::Recipient);
    assert_close(landed.head, 1.0);
    assert_close(landed.opacity, 0.0);
    assert_eq!(
        at(land_at + RECIPIENT_MS - 1.0).phase,
        PacketPhase::Recipient
    );

    controller.frame(land_at + RECIPIENT_MS);
    assert!(controller.frame(land_at + RECIPIENT_MS).is_empty());
    assert!(!controller.is_animating());
    assert_eq!(controller.live_count(), 0);
}

#[test]
fn budget_releases_once_200ms_after_landing() {
    let mut controller = MotionController::new();
    assert!(matches!(
        controller.send(req("e", "Result"), 0.0),
        SendOutcome::Packet(_)
    ));
    assert!(matches!(
        controller.send(req("e", "Result"), 1.0),
        SendOutcome::Packet(_)
    ));
    // Land at 1320 / 1321; the edge's two slots free at 1520 / 1521.
    assert_eq!(
        controller.send(req("e", "Result"), 1519.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
    controller.frame(1519.0);
    assert_eq!(
        controller.send(req("e", "Result"), 1519.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
    assert!(matches!(
        controller.send(req("e", "Result"), 1520.0),
        SendOutcome::Packet(_)
    ));
    assert!(matches!(
        controller.send(req("e", "Result"), 1521.0),
        SendOutcome::Packet(_)
    ));
    assert_eq!(
        controller.send(req("e", "Result"), 1521.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );

    // The next two packets free their slots at 3040 / 3041.
    controller.frame(3039.0);
    assert_eq!(
        controller.send(req("e", "Result"), 3039.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
    controller.frame(3040.0);
    assert!(matches!(
        controller.send(req("e", "Result"), 3040.0),
        SendOutcome::Packet(_)
    ));
    assert_eq!(
        controller.send(req("e", "Result"), 3040.0),
        SendOutcome::Static {
            ack_after_ms: SENDER_MS
        }
    );
}

#[test]
fn reverse_mirrors_head_trail_and_ghosts() {
    let mut forward = MotionController::new();
    let mut backward = MotionController::new();
    forward.send(req("e", "Result"), 0.0);
    let mut reverse_request = req("e", "Result");
    reverse_request.reverse = true;
    backward.send(reverse_request, 0.0);

    let straight = forward.frame(SENDER_MS + 250.0).pop().unwrap();
    let reversed = backward.frame(SENDER_MS + 250.0).pop().unwrap();
    let progress = ease_power1_in_out(0.25);
    assert_close(straight.head, progress);
    assert_close(reversed.head, 1.0 - progress);
    assert_close(straight.trail, (progress - TRAIL_STEP).max(0.0));
    assert_close(reversed.trail, (1.0 - progress + TRAIL_STEP).min(1.0));
    for i in 0..GHOSTS {
        let offset = (i + 1) as f32 * GHOST_STEP;
        assert_close(straight.ghosts[i], (progress - offset).max(0.0));
        assert_close(reversed.ghosts[i], (1.0 - progress + offset).min(1.0));
    }
}

#[test]
fn ghosts_are_behind_the_head_and_clamped_to_the_route() {
    let mut controller = MotionController::new();
    controller.send(req("e", "Result"), 0.0);
    let start = controller.frame(0.0).pop().unwrap();
    assert_eq!(start.ghosts.len(), GHOSTS);
    assert_eq!(start.ghosts, [0.0; GHOSTS]);
    assert_close(start.head, 0.0);
    assert_close(start.trail, 0.0);

    let mid = controller.frame(SENDER_MS + 500.0).pop().unwrap();
    assert_eq!(mid.ghosts.len(), GHOSTS);
    for i in 0..GHOSTS {
        assert!(mid.ghosts[i] <= mid.head, "ghost {i} is ahead of head");
        if i > 0 {
            assert!(mid.ghosts[i] <= mid.ghosts[i - 1], "ghost {i} order");
        }
    }
    assert_close(mid.trail, 0.5 - TRAIL_STEP);

    let landed = controller.frame(SENDER_MS + 1000.0).pop().unwrap();
    for (i, ghost) in landed.ghosts.iter().enumerate() {
        assert_close(*ghost, 1.0 - (i + 1) as f32 * GHOST_STEP);
    }
    assert_close(landed.head, 1.0);
}

#[test]
fn cancel_for_and_clear_release_budgets_and_empty_the_frame() {
    let mut controller = MotionController::new();
    controller.send(req("a", "Result"), 0.0);
    controller.send(req("b", "Result"), 0.0);
    assert!(controller.is_animating());
    assert_eq!(controller.live_count(), 2);

    controller.cancel_for(|key| key == "a");
    let frames = controller.frame(100.0);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].edge_key, "b");
    assert_eq!(controller.live_count(), 1);
    assert!(matches!(
        controller.send(req("a", "Result"), 100.0),
        SendOutcome::Packet(_)
    ));

    controller.clear();
    assert!(controller.frame(100.0).is_empty());
    assert!(!controller.is_animating());
    assert_eq!(controller.live_count(), 0);
    assert!(matches!(
        controller.send(req("a", "Result"), 100.0),
        SendOutcome::Packet(_)
    ));
}

#[test]
fn frames_come_back_in_packet_id_order() {
    let mut controller = MotionController::new();
    for key in ["c", "a", "b"] {
        controller.send(req(key, "Result"), 0.0);
    }
    let ids: Vec<_> = controller
        .frame(100.0)
        .into_iter()
        .map(|frame| frame.id)
        .collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}
