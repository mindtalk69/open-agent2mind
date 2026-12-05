use a2m_api::{ConnectionState, Lifecycle, LiveMessage, SnapshotMessage};
use serde_json::json;

use super::*;

fn snapshot() -> SnapshotMessage {
    let snapshot: a2m_api::Snapshot =
        serde_json::from_str(include_str!("../../a2m-api/tests/fixtures/snapshot.json")).unwrap();
    SnapshotMessage {
        seq: snapshot.seq,
        revision: snapshot.revision,
        reason: None,
        at: None,
        snapshot,
    }
}

fn patch() -> a2m_api::Patch {
    let LiveMessage::Patch(message) =
        serde_json::from_str(include_str!("../../a2m-api/tests/fixtures/patch.json")).unwrap()
    else {
        panic!("expected patch fixture")
    };
    message
}

fn connection() -> a2m_api::ConnectionMessage {
    let LiveMessage::Connection(message) =
        serde_json::from_str(include_str!("../../a2m-api/tests/fixtures/connection.json")).unwrap()
    else {
        panic!("expected connection fixture")
    };
    message
}

fn heartbeat() -> LiveMessage {
    serde_json::from_str(include_str!("../../a2m-api/tests/fixtures/heartbeat.json")).unwrap()
}

fn seeded_store() -> LiveStore {
    let mut store = LiveStore::new();
    assert_eq!(
        store.apply(&LiveMessage::Snapshot(Box::new(snapshot()))),
        Applied::Replaced
    );
    store
}

#[test]
fn fixture_sequence_applies_through_reconnected_snapshot() {
    let mut store = seeded_store();
    let id = snapshot().snapshot.tasks[0].id.clone();
    assert_eq!(store.seq(), 1);
    assert_eq!(store.task(&id).unwrap().lifecycle, Lifecycle::Queued);
    assert_eq!(store.apply(&LiveMessage::Patch(patch())), Applied::Patched);
    assert_eq!(store.seq(), 2);
    assert_eq!(store.task(&id).unwrap().lifecycle, Lifecycle::Completed);
    assert_eq!(
        store.apply(&LiveMessage::Connection(connection())),
        Applied::Patched
    );
    assert_eq!(store.seq(), 3);
    assert!(store.stale());
    assert_eq!(
        store.connection().unwrap().state,
        ConnectionState::Reconnecting
    );

    let reconnected: LiveMessage = serde_json::from_str(include_str!(
        "../../a2m-api/tests/fixtures/reconnected.json"
    ))
    .unwrap();
    assert_eq!(store.apply(&reconnected), Applied::Replaced);
    assert_eq!(store.seq(), 4);
    assert!(!store.stale());
    assert_eq!(
        store.connection().unwrap().state,
        ConnectionState::Connected
    );
    let LiveMessage::Snapshot(message) = reconnected else {
        panic!("expected reconnected snapshot")
    };
    assert_eq!(store.snapshot(), Some(&message.snapshot));
}

#[test]
fn every_incremental_message_needs_an_initial_snapshot() {
    for message in [
        LiveMessage::Patch(patch()),
        LiveMessage::Connection(connection()),
        heartbeat(),
    ] {
        let mut store = LiveStore::new();
        assert_eq!(store.apply(&message), Applied::ResyncNeeded);
        assert!(store.snapshot().is_none());
        assert_eq!(store.seq(), 0);
        assert_eq!(store.boot_id(), None);
        assert_eq!(store.connection(), None);
        assert!(store.stale());
        assert!(store.task("missing").is_none());
        assert!(live_rows(&store).is_empty());
    }
}

#[test]
fn snapshots_replace_all_state_even_with_an_older_sequence_or_new_boot() {
    let mut store = seeded_store();
    store.apply(&LiveMessage::Patch(patch()));
    store.apply(&LiveMessage::Connection(connection()));
    for boot_id in [snapshot().snapshot.boot_id, "restarted".into()] {
        let mut replacement = snapshot();
        replacement.snapshot.boot_id = boot_id.clone();
        replacement.seq = 0;
        replacement.revision = 0;
        replacement.snapshot.seq = 0;
        replacement.snapshot.revision = 0;
        replacement.snapshot.tasks.clear();
        replacement.snapshot.agents.clear();
        replacement.snapshot.coordination = None;
        replacement.snapshot.review = None;
        replacement.snapshot.counts = None;
        replacement.snapshot.last_sync_at = None;
        assert_eq!(
            store.apply(&LiveMessage::Snapshot(Box::new(replacement.clone()))),
            Applied::Replaced
        );
        assert_eq!(store.snapshot(), Some(&replacement.snapshot));
        assert_eq!(store.boot_id(), Some(boot_id.as_str()));
        assert!(live_rows(&store).is_empty());
    }
}

#[test]
fn initial_sse_snapshot_replaces_state_including_missed_range() {
    let mut store = seeded_store();
    let initial: LiveMessage = serde_json::from_str(include_str!(
        "../../a2m-api/tests/fixtures/sse-initial-snapshot.json"
    ))
    .unwrap();
    assert_eq!(store.apply(&initial), Applied::Replaced);
    assert_eq!(store.seq(), 4);
    let LiveMessage::Snapshot(message) = initial else {
        panic!("expected snapshot fixture")
    };
    assert_eq!(store.snapshot(), Some(&message.snapshot));
    assert!(store.snapshot().unwrap().missed.is_some());
}

#[test]
fn patch_upserts_deletes_and_replaces_supplied_metadata() {
    let mut initial = snapshot();
    let mut retained = initial.snapshot.tasks[0].clone();
    retained.id = "retained".into();
    let mut removed = retained.clone();
    removed.id = "removed".into();
    initial.snapshot.tasks.extend([retained.clone(), removed]);
    initial.snapshot.stale = true;
    let mut expected = initial.snapshot.clone();
    let mut store = LiveStore::new();
    store.apply(&LiveMessage::Snapshot(Box::new(initial)));

    let mut update = patch();
    let mut inserted = update.tasks[0].clone();
    inserted.id = "inserted".into();
    update.tasks.push(inserted.clone());
    update.removed = vec!["removed".into(), "absent".into()];
    update.agents = vec![json!({"id": "new-agent"})];
    update.review = None;
    update.counts = Some(json!({"total": 3}));
    update.coordination = Some(Some(json!({"observed": false})));
    update.last_sync_at = Some("2026-12-06T11:00:00Z".into());
    expected.tasks = vec![update.tasks[0].clone(), retained, inserted];
    expected.seq = update.seq;
    expected.revision = update.revision;
    expected.agents = update.agents.clone();
    expected.review = update.review.clone();
    expected.counts = update.counts.clone();
    expected.coordination = update.coordination.clone().flatten();
    expected.connection = update.connection.clone();
    expected.last_sync_at = update.last_sync_at.clone();

    assert_eq!(store.apply(&LiveMessage::Patch(update)), Applied::Patched);
    assert_eq!(store.snapshot(), Some(&expected));
    assert!(store.task("removed").is_none());
    assert!(store.task("inserted").is_some());
}

#[test]
fn patch_preserves_omitted_coordination_and_removal_wins_over_upsert() {
    let mut store = seeded_store();
    let coordination = store.snapshot().unwrap().coordination.clone();
    let mut update = patch();
    let id = update.tasks[0].id.clone();
    update.coordination = None;
    update.removed.push(id.clone());
    update.agents.clear();
    update.review = None;
    update.counts = None;
    assert_eq!(store.apply(&LiveMessage::Patch(update)), Applied::Patched);
    let state = store.snapshot().unwrap();
    assert_eq!(state.coordination, coordination);
    assert!(state.agents.is_empty());
    assert!(state.review.is_none());
    assert!(state.counts.is_none());
    assert!(store.task(&id).is_none());
}

#[test]
fn connection_changes_only_connection_metadata_and_ordering() {
    let mut store = seeded_store();
    store.apply(&LiveMessage::Patch(patch()));
    let mut expected = store.snapshot().unwrap().clone();
    let mut update = connection();
    update.last_sync_at = None;
    expected.connection = update.connection.clone();
    expected.stale = update.stale;
    expected.seq = update.seq;
    expected.revision = update.revision;
    expected.last_sync_at = None;
    assert_eq!(
        store.apply(&LiveMessage::Connection(update)),
        Applied::Patched
    );
    assert_eq!(store.snapshot(), Some(&expected));
}

#[test]
fn out_of_order_messages_do_not_mutate_any_state() {
    for is_connection in [false, true] {
        for (seq, boot, applied) in [
            (0, None, Applied::Ignored),
            (1, None, Applied::Ignored),
            (3, None, Applied::ResyncNeeded),
            (2, Some("restarted"), Applied::ResyncNeeded),
            (1, Some("restarted"), Applied::ResyncNeeded),
        ] {
            let mut store = seeded_store();
            let before = store.snapshot().unwrap().clone();
            let message = if is_connection {
                let mut update = connection();
                update.seq = seq;
                if let Some(boot) = boot {
                    update.boot_id = boot.into();
                }
                LiveMessage::Connection(update)
            } else {
                let mut update = patch();
                update.seq = seq;
                if let Some(boot) = boot {
                    update.boot_id = boot.into();
                }
                LiveMessage::Patch(update)
            };
            assert_eq!(store.apply(&message), applied);
            assert_eq!(store.snapshot(), Some(&before));
        }
    }
}

#[test]
fn a_gap_after_sequence_three_requests_resync_then_a_snapshot_recovers() {
    let mut store = seeded_store();
    store.apply(&LiveMessage::Patch(patch()));
    store.apply(&LiveMessage::Connection(connection()));
    let before = store.snapshot().unwrap().clone();
    let mut gap = patch();
    gap.seq = 5;
    assert_eq!(store.apply(&LiveMessage::Patch(gap)), Applied::ResyncNeeded);
    assert_eq!(store.snapshot(), Some(&before));
    let reconnected = serde_json::from_str(include_str!(
        "../../a2m-api/tests/fixtures/reconnected.json"
    ))
    .unwrap();
    assert_eq!(store.apply(&reconnected), Applied::Replaced);
    assert_eq!(store.seq(), 4);
}

#[test]
fn duplicate_patch_and_connection_are_ignored() {
    let mut store = seeded_store();
    for message in [
        LiveMessage::Patch(patch()),
        LiveMessage::Connection(connection()),
    ] {
        assert_eq!(store.apply(&message), Applied::Patched);
        let before = store.snapshot().unwrap().clone();
        assert_eq!(store.apply(&message), Applied::Ignored);
        assert_eq!(store.snapshot(), Some(&before));
    }
}

#[test]
fn heartbeat_changes_only_connection_staleness_and_sync_time() {
    let mut store = seeded_store();
    store.apply(&LiveMessage::Patch(patch()));
    store.apply(&LiveMessage::Connection(connection()));
    let mut expected = store.snapshot().unwrap().clone();
    let LiveMessage::Heartbeat(mut update) = heartbeat() else {
        panic!("expected heartbeat fixture")
    };
    update.last_sync_at = Some("2026-12-06T12:00:00Z".into());
    expected.connection = update.connection.clone();
    expected.stale = update.stale;
    expected.last_sync_at = update.last_sync_at.clone();
    for seq in [4, 0, u64::MAX] {
        update.seq = seq;
        update.revision = seq;
        assert_eq!(
            store.apply(&LiveMessage::Heartbeat(update.clone())),
            Applied::Patched
        );
        assert_eq!(store.seq(), 3);
        assert_eq!(store.snapshot(), Some(&expected));
    }
}

#[test]
fn sequence_at_u64_max_ignores_duplicates_without_overflow() {
    let mut initial = snapshot();
    initial.seq = u64::MAX;
    initial.snapshot.seq = u64::MAX;
    let mut store = LiveStore::new();
    store.apply(&LiveMessage::Snapshot(Box::new(initial)));
    let mut update = patch();
    update.seq = u64::MAX;
    assert_eq!(store.apply(&LiveMessage::Patch(update)), Applied::Ignored);
}

#[test]
fn live_rows_sort_by_active_rank_newest_timestamp_and_id() {
    let mut initial = snapshot();
    let template = initial.snapshot.tasks[0].clone();
    initial.snapshot.tasks = [
        (
            "inactive-queued",
            false,
            Lifecycle::Queued,
            Some("2026-12-06T12:00:00Z"),
        ),
        (
            "running",
            true,
            Lifecycle::Running,
            Some("2026-12-06T12:00:00Z"),
        ),
        (
            "queued-old",
            true,
            Lifecycle::Queued,
            Some("2026-12-05T12:00:00Z"),
        ),
        (
            "queued-b",
            true,
            Lifecycle::Queued,
            Some("2026-12-06T12:00:00Z"),
        ),
        ("unknown", true, Lifecycle::Unknown, None),
        (
            "completed",
            false,
            Lifecycle::Completed,
            Some("2026-12-06T12:00:00Z"),
        ),
        (
            "queued-a",
            true,
            Lifecycle::Queued,
            Some("2026-12-06T12:00:00Z"),
        ),
        ("queued-undated", true, Lifecycle::Queued, None),
        ("dispatching", true, Lifecycle::Dispatching, None),
        ("waiting", true, Lifecycle::Waiting, None),
        ("assignment", true, Lifecycle::VerifyingAssignment, None),
    ]
    .into_iter()
    .map(|(id, active, lifecycle, updated_at)| {
        let mut task = template.clone();
        task.id = id.into();
        task.active = active;
        task.lifecycle = lifecycle;
        task.updated_at = updated_at.map(str::to_owned);
        task
    })
    .collect();
    let mut store = LiveStore::new();
    store.apply(&LiveMessage::Snapshot(Box::new(initial)));
    assert_eq!(
        live_rows(&store)
            .iter()
            .map(|task| task.id.as_str())
            .collect::<Vec<_>>(),
        [
            "queued-a",
            "queued-b",
            "queued-old",
            "queued-undated",
            "assignment",
            "dispatching",
            "running",
            "waiting",
            "unknown",
            "inactive-queued",
            "completed"
        ]
    );
}

#[test]
fn plan_rows_sort_by_id_and_format_display_fields() {
    let response = serde_json::from_value(json!({
        "ok": true,
        "plans": [
            {"id": "z", "revision": 2, "state": "running", "stateLabel": "Running", "tone": "mint", "project": "proj", "counts": {"running": 2, "accepted": 1}},
            {"id": "a", "revision": 1, "state": "draft", "stateLabel": "Draft", "tone": "idle"}
        ]
    })).unwrap();
    assert_eq!(
        plan_rows(&response),
        vec![
            PlanRow {
                id: "a".into(),
                state: "draft".into(),
                state_label: "Draft".into(),
                project: String::new(),
                revision: "1".into(),
                counts: String::new()
            },
            PlanRow {
                id: "z".into(),
                state: "running".into(),
                state_label: "Running".into(),
                project: "proj".into(),
                revision: "2".into(),
                counts: "accepted: 1, running: 2".into()
            },
        ]
    );
}

#[test]
fn assessment_rows_sort_newest_first_and_format_stage_names_and_revisions() {
    let response = serde_json::from_value(json!({
        "ok": true,
        "assessments": [
            {"id": "old", "state": "queued", "revision": 3, "updatedAt": "2026-12-05T12:00:00Z"},
            {"id": "undated", "state": "unknown"},
            {"id": "new", "state": "running", "project": "proj", "revision": "r4", "updatedAt": "2026-12-06T12:00:00Z", "stages": ["local", "evidence", "verification"]}
        ]
    })).unwrap();
    assert_eq!(
        assessment_rows(&response),
        vec![
            AssessmentRow {
                id: "new".into(),
                state: "running".into(),
                project: "proj".into(),
                revision: "r4".into(),
                stages: "local, evidence, verification".into()
            },
            AssessmentRow {
                id: "old".into(),
                state: "queued".into(),
                project: String::new(),
                revision: "3".into(),
                stages: String::new()
            },
            AssessmentRow {
                id: "undated".into(),
                state: "unknown".into(),
                project: String::new(),
                revision: String::new(),
                stages: String::new()
            },
        ]
    );
}

#[test]
fn empty_responses_have_no_rows() {
    assert!(plan_rows(&serde_json::from_value(json!({"ok": true})).unwrap()).is_empty());
    assert!(assessment_rows(&serde_json::from_value(json!({"ok": true})).unwrap()).is_empty());
}

#[test]
fn notices_seed_then_alert_once_per_new_undismissed_id() {
    let mut tracker = NoticeTracker::default();
    let initial = serde_json::from_value(json!({
        "ok": true, "notices": [{"id": "old", "at": "t1"}, {"id": "seed-dismissed", "at": "t1", "dismissed": true}]
    })).unwrap();
    assert!(tracker.update(&initial).is_empty());
    let mut next: a2m_api::NoticesResponse = serde_json::from_value(json!({
        "ok": true, "notices": [
            {"id": "old", "at": "t2", "title": "updated"},
            {"id": "seed-dismissed", "at": "t2"},
            {"id": "new", "at": "t2", "title": "New notice"},
            {"id": "new", "at": "t2", "title": "New notice"},
            {"id": "dismissed", "at": "t2", "dismissed": true}
        ]
    }))
    .unwrap();
    assert_eq!(tracker.update(&next), vec![next.notices[2].clone()]);
    assert!(tracker.update(&next).is_empty());
    next.notices.last_mut().unwrap().dismissed = false;
    assert!(tracker.update(&next).is_empty());
    let empty = serde_json::from_value(json!({"ok": true})).unwrap();
    assert!(tracker.update(&empty).is_empty());
    assert!(tracker.update(&next).is_empty());
}

#[test]
fn an_empty_first_notice_response_still_seeds_the_tracker() {
    let mut tracker = NoticeTracker::default();
    let empty = serde_json::from_value(json!({"ok": true})).unwrap();
    assert!(tracker.update(&empty).is_empty());
    let response: a2m_api::NoticesResponse = serde_json::from_value(json!({
        "ok": true, "notices": [{"id": "new", "at": "t1"}]
    }))
    .unwrap();
    assert_eq!(tracker.update(&response), response.notices);
}
