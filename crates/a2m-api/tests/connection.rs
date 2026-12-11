use a2m_api::*;
use serde_json::json;

#[test]
fn connection_states_use_snake_case_names() {
    for (state, name) in [
        (ConnectionState::Connecting, "connecting"),
        (ConnectionState::Connected, "connected"),
        (ConnectionState::Reconnecting, "reconnecting"),
        (ConnectionState::Disconnected, "disconnected"),
    ] {
        assert_eq!(serde_json::to_value(state).unwrap(), json!(name));
        assert_eq!(
            serde_json::from_value::<ConnectionState>(json!(name)).unwrap(),
            state
        );
    }
}

#[test]
fn an_unrecognised_connection_state_is_unknown() {
    assert_eq!(
        serde_json::from_value::<ConnectionState>(json!("offline")).unwrap(),
        ConnectionState::Unknown
    );
}

#[test]
fn connection_defaults_detail_and_optional_times() {
    let connection: Connection = serde_json::from_value(json!({"state": "connecting"})).unwrap();
    assert_eq!(connection.state, ConnectionState::Connecting);
    assert_eq!(connection.detail, "");
    assert_eq!(connection.at, None);
    assert_eq!(connection.since, None);

    let connection: Connection = serde_json::from_value(json!({
        "state": "reconnecting",
        "detail": "retry 1",
        "at": "t1",
        "since": "t0",
    }))
    .unwrap();
    assert_eq!(connection.state, ConnectionState::Reconnecting);
    assert_eq!(connection.detail, "retry 1");
    assert_eq!(connection.at.as_deref(), Some("t1"));
    assert_eq!(connection.since.as_deref(), Some("t0"));
}

#[test]
fn live_source_names_are_lowercase_and_closed() {
    for (source, name) in [
        (LiveSource::Dispatch, "dispatch"),
        (LiveSource::Orca, "orca"),
    ] {
        assert_eq!(serde_json::to_value(source).unwrap(), json!(name));
        assert_eq!(
            serde_json::from_value::<LiveSource>(json!(name)).unwrap(),
            source
        );
    }

    assert!(serde_json::from_value::<LiveSource>(json!("other")).is_err());
}
