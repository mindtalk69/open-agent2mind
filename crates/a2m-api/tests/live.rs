//! Contract tests: fixtures come from agent2mind's own live-state.mjs (tools/gen-live-fixtures.mjs).

use a2m_api::*;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn snapshot_body() {
    let s: Snapshot = serde_json::from_str(&fixture("snapshot.json")).unwrap();
    assert_eq!(s.schema_version, SCHEMA_VERSION);
    assert_eq!(s.seq, 1);
    assert_eq!(s.connection.state, ConnectionState::Connected);
    assert_eq!(s.tasks[0].lifecycle, Lifecycle::Queued);
}

#[test]
fn sse_initial_snapshot_with_missed_range() {
    let m: LiveMessage = serde_json::from_str(&fixture("sse-initial-snapshot.json")).unwrap();
    let LiveMessage::Snapshot(m) = m else {
        panic!("not a snapshot")
    };
    assert_eq!(
        m.snapshot.missed,
        Some(MissedRange {
            from: 1,
            to: 1,
            updates: 1
        })
    );
    assert_eq!(m.reason, None);
}

#[test]
fn patch_connection_heartbeat_reconnected() {
    let LiveMessage::Patch(p) = serde_json::from_str(&fixture("patch.json")).unwrap() else {
        panic!()
    };
    assert_eq!(p.seq, 2);
    assert_eq!(p.tasks[0].lifecycle, Lifecycle::Completed);
    assert!(p.tasks[0].lifecycle.is_terminal());
    assert_eq!(p.tasks[0].review.state, "unreviewed");
    assert!(p.tasks[0].review.required);
    assert!(
        p.coordination.is_some(),
        "coordination changed in this patch"
    );

    let LiveMessage::Connection(c) = serde_json::from_str(&fixture("connection.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(c.connection.state, ConnectionState::Reconnecting);
    assert!(c.stale);

    let LiveMessage::Heartbeat(h) = serde_json::from_str(&fixture("heartbeat.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(h.seq, 4);

    let LiveMessage::Snapshot(r) = serde_json::from_str(&fixture("reconnected.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(r.reason.as_deref(), Some("reconnected"));
    assert_eq!(r.snapshot.connection.state, ConnectionState::Connected);
}

#[test]
fn live_state_both_kinds() {
    let LiveState::Patches { messages, seq, .. } =
        serde_json::from_str(&fixture("state-patches.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(seq, 3);
    assert_eq!(
        messages.iter().map(LiveMessage::seq).collect::<Vec<_>>(),
        vec![2, 3]
    );

    let LiveState::Snapshot { snapshot } =
        serde_json::from_str(&fixture("state-snapshot.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(snapshot.missed, None);
}

#[test]
fn unknown_lifecycle_and_fields_survive() {
    let mut v: serde_json::Value = serde_json::from_str(&fixture("snapshot.json")).unwrap();
    v["tasks"][0]["lifecycle"] = "teleporting".into();
    v["tasks"][0]["newField"] = 7.into();
    let s: Snapshot = serde_json::from_value(v).unwrap();
    assert_eq!(s.tasks[0].lifecycle, Lifecycle::Unknown);
    assert_eq!(s.tasks[0].extra["newField"], 7);
}

#[test]
fn routes_are_get_paths() {
    let (p, q) = Route::LiveState {
        source: LiveSource::Dispatch,
        run: None,
        since: Some(3),
        boot: Some("b".into()),
    }
    .path_and_query();
    assert_eq!(p, "/api/live/state");
    assert_eq!(
        q,
        vec![
            ("source", "dispatch".into()),
            ("since", "3".into()),
            ("boot", "b".into())
        ]
    );
    assert_eq!(
        Route::Plan { id: "oa2m".into() }.path_and_query().0,
        "/api/plans/oa2m"
    );
}

#[test]
fn patch_coordination_absent_null_and_value_are_distinct() {
    let mut v: serde_json::Value = serde_json::from_str(&fixture("patch.json")).unwrap();
    let parse =
        |v: &serde_json::Value| match serde_json::from_value::<LiveMessage>(v.clone()).unwrap() {
            LiveMessage::Patch(p) => p.coordination,
            _ => panic!("not a patch"),
        };
    assert!(matches!(parse(&v), Some(Some(_))));
    v["coordination"] = serde_json::Value::Null;
    assert_eq!(parse(&v), Some(None));
    v.as_object_mut().unwrap().remove("coordination");
    assert_eq!(parse(&v), None);
}
