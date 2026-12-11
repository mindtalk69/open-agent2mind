use a2m_api::*;
use serde_json::json;

const ALL: [Lifecycle; 15] = [
    Lifecycle::Queued,
    Lifecycle::VerifyingAssignment,
    Lifecycle::Dispatching,
    Lifecycle::Running,
    Lifecycle::Waiting,
    Lifecycle::Blocked,
    Lifecycle::Verifying,
    Lifecycle::AwaitingReview,
    Lifecycle::AwaitingOrchestrator,
    Lifecycle::AwaitingHuman,
    Lifecycle::Cancelling,
    Lifecycle::Completed,
    Lifecycle::Failed,
    Lifecycle::Cancelled,
    Lifecycle::Unknown,
];

#[test]
fn rank_orders_the_lifecycle() {
    let expected = [
        (Lifecycle::Queued, 1),
        (Lifecycle::VerifyingAssignment, 2),
        (Lifecycle::Dispatching, 3),
        (Lifecycle::Running, 4),
        (Lifecycle::Waiting, 5),
        (Lifecycle::Blocked, 5),
        (Lifecycle::Verifying, 5),
        (Lifecycle::AwaitingReview, 5),
        (Lifecycle::AwaitingOrchestrator, 5),
        (Lifecycle::AwaitingHuman, 5),
        (Lifecycle::Cancelling, 5),
        (Lifecycle::Unknown, 8),
        (Lifecycle::Completed, 9),
        (Lifecycle::Failed, 9),
        (Lifecycle::Cancelled, 9),
    ];

    for (lifecycle, rank) in expected {
        assert_eq!(lifecycle.rank(), rank);
    }
}

#[test]
fn terminal_states_are_exactly_completed_failed_cancelled() {
    for lifecycle in ALL {
        let is_terminal = matches!(
            lifecycle,
            Lifecycle::Completed | Lifecycle::Failed | Lifecycle::Cancelled
        );
        assert_eq!(lifecycle.is_terminal(), is_terminal);
        if is_terminal {
            assert_eq!(lifecycle.rank(), 9);
        }
    }
}

#[test]
fn review_states_are_exactly_the_three_awaiting_states() {
    for lifecycle in ALL {
        let is_review = matches!(
            lifecycle,
            Lifecycle::AwaitingReview | Lifecycle::AwaitingOrchestrator | Lifecycle::AwaitingHuman
        );
        assert_eq!(lifecycle.is_review(), is_review);
    }
}

#[test]
fn wire_names_are_snake_case() {
    assert_eq!(
        serde_json::to_value(Lifecycle::VerifyingAssignment).unwrap(),
        json!("verifying_assignment")
    );
    assert_eq!(
        serde_json::to_value(Lifecycle::AwaitingOrchestrator).unwrap(),
        json!("awaiting_orchestrator")
    );
    assert_eq!(
        serde_json::to_value(Lifecycle::Queued).unwrap(),
        json!("queued")
    );
    assert_eq!(
        serde_json::from_value::<Lifecycle>(json!("awaiting_human")).unwrap(),
        Lifecycle::AwaitingHuman
    );
}

#[test]
fn an_unrecognised_state_is_unknown() {
    let lifecycle = serde_json::from_value::<Lifecycle>(json!("paused")).unwrap();
    assert_eq!(lifecycle, Lifecycle::Unknown);
    assert!(!lifecycle.is_terminal());
    assert!(!lifecycle.is_review());
}
