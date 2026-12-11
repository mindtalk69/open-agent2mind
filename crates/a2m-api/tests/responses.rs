use a2m_api::*;
use serde_json::json;

#[test]
fn plan_response_reads_camel_case_fields() {
    let response: PlanResponse = serde_json::from_value(json!({
        "ok": true,
        "plan": {
            "id": "p1",
            "revision": 3,
            "state": "ready",
            "stateLabel": "Ready",
            "tone": "positive",
            "orchestratorLabel": "Orchestrator",
            "hermesLabel": "Hermes",
            "tasks": [{
                "id": "t1",
                "state": "ready",
                "agent": "codex",
                "attempt": 1,
                "dependsOn": ["t0"]
            }]
        }
    }))
    .unwrap();

    assert_eq!(response.plan.revision, 3);
    assert_eq!(response.plan.state_label, "Ready");
    assert_eq!(
        response.plan.orchestrator_label.as_deref(),
        Some("Orchestrator")
    );
    assert_eq!(response.plan.hermes_label.as_deref(), Some("Hermes"));
    assert_eq!(response.plan.tasks[0].depends_on, ["t0"]);
}

#[test]
fn plan_summary_defaults_and_keeps_unknown_keys() {
    let plan: PlanSummary = serde_json::from_value(json!({
        "id": "p1",
        "revision": 3,
        "state": "ready",
        "stateLabel": "Ready",
        "tone": "positive",
        "store": "file"
    }))
    .unwrap();

    assert!(plan.tasks.is_empty());
    assert!(plan.blocking.is_empty());
    assert!(plan.advisory.is_empty());
    assert_eq!(plan.objective, None);
    assert_eq!(plan.extra["store"], "file");
}

#[test]
fn assessments_response_defaults_enabled_and_reads_summaries() {
    let response: AssessmentsResponse = serde_json::from_value(json!({
        "ok": true,
        "assessments": [{
            "id": "a1",
            "taskId": "t1",
            "state": "ready",
            "updatedAt": "2026-12-11T00:00:00Z",
            "requires": ["capacity"],
            "run": 2
        }]
    }))
    .unwrap();

    assert!(!response.enabled);
    assert_eq!(response.assessments[0].task_id.as_deref(), Some("t1"));
    assert_eq!(
        response.assessments[0].updated_at.as_deref(),
        Some("2026-12-11T00:00:00Z")
    );
    assert_eq!(response.assessments[0].requires.len(), 1);
    assert!(response.assessments[0].stages.is_empty());
    assert_eq!(response.assessments[0].extra["run"], 2);
}

#[test]
fn notices_response_defaults() {
    let response: NoticesResponse = serde_json::from_value(json!({"ok": true})).unwrap();

    assert_eq!(response.at, None);
    assert!(response.notices.is_empty());
    assert_eq!(response.unread, 0);
}

#[test]
fn notice_defaults_dismissed_and_keeps_extra() {
    let notice: Notice = serde_json::from_value(json!({
        "id": "n1",
        "at": "2026-12-11T00:00:00Z",
        "kind": "info",
        "severity": "low",
        "body": "x"
    }))
    .unwrap();

    assert!(!notice.dismissed);
    assert_eq!(notice.kind.as_deref(), Some("info"));
    assert_eq!(notice.extra["body"], "x");
}

#[test]
fn version_response_flattens_build_fields() {
    let response: VersionResponse = serde_json::from_value(json!({
        "ok": true,
        "label": "1.2.3",
        "commit": "abc",
        "builtAt": "t"
    }))
    .unwrap();

    assert_eq!(response.label.as_deref(), Some("1.2.3"));
    assert_eq!(response.build["commit"], "abc");
    assert_eq!(response.build["builtAt"], "t");
    assert!(!response.build.contains_key("ok"));
    assert!(!response.build.contains_key("label"));
}
