use a2m_api::*;

#[test]
fn fixed_routes_have_no_query() {
    for (route, path) in [
        (Route::State, "/api/state"),
        (Route::Plans, "/api/plans"),
        (Route::Assessments, "/api/assessments"),
        (Route::Coordination, "/api/coordination"),
        (Route::Notices, "/api/notices"),
        (Route::Version, "/api/version"),
        (Route::ProjectsAudit, "/api/projects/audit"),
        (
            Route::OrchestratorProfiles,
            "/api/roles/orchestrator-profiles",
        ),
        (Route::Roles, "/api/roles"),
    ] {
        assert_eq!(route.path_and_query(), (path.into(), vec![]), "{route:?}");
    }
}

#[test]
fn id_routes_put_the_id_in_the_path() {
    assert_eq!(
        Route::Plan { id: "p-1".into() }.path_and_query(),
        ("/api/plans/p-1".into(), vec![])
    );
    assert_eq!(
        Route::ProjectFleet {
            name: "oa2m".into(),
        }
        .path_and_query(),
        ("/api/projects/oa2m/fleet".into(), vec![])
    );
}

#[test]
fn live_stream_query() {
    assert_eq!(
        Route::LiveStream {
            source: LiveSource::Dispatch,
            run: None,
        }
        .path_and_query(),
        (
            "/api/live/stream".into(),
            vec![("source", "dispatch".into())]
        )
    );
    assert_eq!(
        Route::LiveStream {
            source: LiveSource::Orca,
            run: Some("r1".into()),
        }
        .path_and_query(),
        (
            "/api/live/stream".into(),
            vec![("source", "orca".into()), ("run", "r1".into())]
        )
    );
}

#[test]
fn live_state_query_order() {
    assert_eq!(
        Route::LiveState {
            source: LiveSource::Dispatch,
            run: Some("r1".into()),
            since: Some(42),
            boot: Some("b".into()),
        }
        .path_and_query(),
        (
            "/api/live/state".into(),
            vec![
                ("source", "dispatch".into()),
                ("run", "r1".into()),
                ("since", "42".into()),
                ("boot", "b".into())
            ]
        )
    );
    assert_eq!(
        Route::LiveState {
            source: LiveSource::Dispatch,
            run: None,
            since: None,
            boot: None,
        }
        .path_and_query(),
        (
            "/api/live/state".into(),
            vec![("source", "dispatch".into())]
        )
    );
}

#[test]
fn coordination_inbox_limit() {
    assert_eq!(
        Route::CoordinationInbox { limit: None }.path_and_query(),
        ("/api/coordination/inbox".into(), vec![])
    );
    assert_eq!(
        Route::CoordinationInbox { limit: Some(5) }.path_and_query(),
        (
            "/api/coordination/inbox".into(),
            vec![("limit", "5".into())]
        )
    );
}

#[test]
fn runs_log_query() {
    assert_eq!(
        Route::RunsLog {
            project: "p".into(),
            worktree: "w".into(),
            offset: 7,
        }
        .path_and_query(),
        (
            "/api/runs/log".into(),
            vec![
                ("project", "p".into()),
                ("worktree", "w".into()),
                ("offset", "7".into())
            ]
        )
    );
}

#[test]
fn orca_output_cursor() {
    assert_eq!(
        Route::OrcaOutput {
            dispatch: "d1".into(),
            cursor: None,
        }
        .path_and_query(),
        (
            "/api/runs/orca-output".into(),
            vec![("dispatch", "d1".into())]
        )
    );
    assert_eq!(
        Route::OrcaOutput {
            dispatch: "d1".into(),
            cursor: Some("c".into()),
        }
        .path_and_query(),
        (
            "/api/runs/orca-output".into(),
            vec![("dispatch", "d1".into()), ("cursor", "c".into())]
        )
    );
}
