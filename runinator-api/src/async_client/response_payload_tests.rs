//! Workflow and credential envelopes retain their API error contracts.
use super::*;
use runinator_models::json;

#[test]
fn workflow_envelope_preserves_run_fields_and_ignores_envelope_metadata() {
    let id = uuid::Uuid::new_v4();
    let body = json!({
        "run": {
            "id": id,
            "workflow_id": uuid::Uuid::new_v4(),
            "status": "running",
            "parameters": { "nested": [1, null, "value"] },
            "created_at": "2026-10-07T12:00:00Z",
            "name": "named run",
            "correlation_key": "correlation",
            "trigger_metadata": { "source": "test" }
        },
        "continuations": []
    });
    let run = workflow_run(&body).unwrap();
    assert_eq!(run.id, id);
    assert_eq!(run.parameters, body["run"]["parameters"]);
    assert_eq!(run.name.as_deref(), Some("named run"));
    assert_eq!(run.correlation_key.as_deref(), Some("correlation"));
    assert_eq!(run.trigger_metadata, body["run"]["trigger_metadata"]);
    assert!(run.workflow_snapshot.is_none());
}

#[test]
fn workflow_envelope_distinguishes_missing_run_from_invalid_run() {
    for body in [json!({}), json!([]), json!(null)] {
        assert!(matches!(
            workflow_run(&body),
            Err(ApiError::UnexpectedResponse(message)) if message == "missing run"
        ));
    }
    for run in [json!(null), json!({}), json!("invalid")] {
        let expected = serde_json::from_value::<WorkflowRun>(run.clone().into())
            .unwrap_err()
            .to_string();
        assert!(matches!(
            workflow_run(&json!({ "run": run })),
            Err(ApiError::UnexpectedResponse(message)) if message == expected
        ));
    }
}

#[test]
fn credential_envelope_requires_a_string_but_accepts_empty_secrets() {
    for body in [json!({}), json!({ "value": null }), json!({ "value": 1 })] {
        assert!(matches!(
            credential_secret(&body),
            Err(ApiError::UnexpectedResponse(message)) if message == "missing credential secret"
        ));
    }
    for secret in ["", " secret\n", "secret"] {
        assert_eq!(
            credential_secret(&json!({ "value": secret })).unwrap(),
            secret
        );
    }
}
