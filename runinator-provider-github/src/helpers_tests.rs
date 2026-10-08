use super::*;

#[test]
fn marked_pull_body_preserves_existing_markers_and_empty_body_format() {
    let marker = "<!-- runinator-operation:key -->";
    assert_eq!(marked_pull_body("", "key"), marker);
    assert_eq!(marked_pull_body("body", "key"), format!("body\n\n{marker}"));
    let existing = format!("body\n{marker}\ntrailing text");
    assert_eq!(marked_pull_body(&existing, "key"), existing);
}

#[test]
fn operation_key_keeps_explicit_precedence_and_original_whitespace() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "github".into(),
        action_function: "ensure_pr".into(),
        parameters: runinator_models::json!({}),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: Some("fallback".into()),
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    assert_eq!(operation_key(None, &request).unwrap(), "fallback");
    assert_eq!(
        operation_key(Some(" key ".into()), &request).unwrap(),
        " key "
    );
    assert!(operation_key(Some(" \t".into()), &request).is_err());
}

#[test]
fn check_summary_preserves_raw_data_and_failure_precedence() {
    let raw = json!({"check_runs": [
        {"status": "queued", "conclusion": "failure"},
        {"status": "queued", "conclusion": "success"},
        {"status": "completed", "conclusion": "unknown"},
        {"status": "completed", "conclusion": ""},
        {"status": "completed", "conclusion": "skipped"}
    ]});
    let summary = summarize_check_runs(raw.clone());
    assert_eq!(summary["raw"], raw);
    assert_eq!(summary["status"], "failed");
    assert_eq!(summary["failed"], 2);
    assert_eq!(summary["pending"], 2);
    assert_eq!(summary["passed"], 1);
    assert_eq!(summary["total"], 5);
    for raw in [
        json!({}),
        json!({"check_runs": null}),
        json!({"check_runs": []}),
    ] {
        let summary = summarize_check_runs(raw.clone());
        assert_eq!(summary["status"], "pending");
        assert_eq!(summary["total"], 0);
        assert_eq!(summary["raw"], raw);
    }
}

#[test]
fn exact_revision_summary_keeps_missing_sha_and_rejects_first_mismatch() {
    let response = exact_revision_checks_summary_response(
        json!({"check_runs": [{"status": "completed", "conclusion": "success"}]}),
        "expected",
    )
    .unwrap();
    let output: Value = response.output_json.unwrap().into();
    assert_eq!(output["revision"], "expected");
    assert_eq!(output["status"], "passed");
    let error = exact_revision_checks_summary_response(
        json!({"check_runs": [{"head_sha": "first"}, {"head_sha": "second"}]}),
        "expected",
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected expected, received first")
    );
}
