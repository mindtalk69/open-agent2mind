//! Contract tests for `LiveMessage` seq access, serde defaults and the closed `type` tag.

use a2m_api::*;
use serde_json::json;

#[test]
fn seq_reads_patch_connection_and_heartbeat() {
    let patch: LiveMessage = serde_json::from_value(json!({
        "type": "patch",
        "source": "dispatch",
        "bootId": "boot-1",
        "seq": 7,
        "revision": 7,
        "at": "t7",
        "connection": {"state": "connected"},
    }))
    .unwrap();

    let connection: LiveMessage = serde_json::from_value(json!({
        "type": "connection",
        "source": "dispatch",
        "bootId": "boot-1",
        "seq": 8,
        "revision": 8,
        "at": "t8",
        "connection": {"state": "connected"},
        "stale": false,
    }))
    .unwrap();

    let heartbeat: LiveMessage = serde_json::from_value(json!({
        "type": "heartbeat",
        "seq": 9,
        "revision": 9,
        "at": "t9",
        "connection": {"state": "connected"},
        "stale": false,
    }))
    .unwrap();

    assert_eq!(patch.seq(), 7);
    assert_eq!(connection.seq(), 8);
    assert_eq!(heartbeat.seq(), 9);
}

#[test]
fn a_connection_message_defaults_its_detail() {
    let m: LiveMessage = serde_json::from_value(json!({
        "type": "connection",
        "source": "dispatch",
        "bootId": "boot-1",
        "seq": 8,
        "revision": 8,
        "at": "t8",
        "connection": {"state": "connected"},
        "stale": true,
    }))
    .unwrap();
    let LiveMessage::Connection(m) = m else {
        panic!("not a connection message")
    };
    assert_eq!(m.detail, "");
    assert!(m.stale);
}

#[test]
fn a_patch_without_lists_defaults_them_empty() {
    let m: LiveMessage = serde_json::from_value(json!({
        "type": "patch",
        "source": "dispatch",
        "bootId": "boot-1",
        "seq": 7,
        "revision": 7,
        "at": "t7",
        "connection": {"state": "connected"},
    }))
    .unwrap();
    let LiveMessage::Patch(p) = m else {
        panic!("not a patch")
    };
    assert!(p.tasks.is_empty());
    assert!(p.removed.is_empty());
    assert!(p.agents.is_empty());
    assert_eq!(p.coordination, None);
}

#[test]
fn an_unknown_message_type_is_an_error() {
    assert!(serde_json::from_value::<LiveMessage>(json!({"type": "bogus", "seq": 1})).is_err());
}
