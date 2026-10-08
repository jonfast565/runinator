use super::*;
use runinator_models::json;
use runinator_models::runs::ProviderExecutionRequest;

#[test]
fn metadata_includes_comments_action() {
    let provider = JiraProvider;
    let metadata = provider.metadata();
    let comments = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "comments")
        .expect("comments action is advertised");
    assert!(
        comments
            .results
            .iter()
            .any(|result| result.name == "images")
    );
    assert!(
        comments
            .parameters
            .iter()
            .any(|p| p.name == "download_dir" && !p.required)
    );
}

#[test]
fn renders_adf_comment_body_with_image() {
    let body = serde_json::json!({
        "type": "doc",
        "version": 1,
        "content": [
            {
                "type": "paragraph",
                "content": [
                    { "type": "text", "text": "Please fix the layout, see " },
                    { "type": "text", "text": "this screenshot:" }
                ]
            },
            {
                "type": "mediaSingle",
                "content": [
                    { "type": "media", "attrs": { "type": "file", "id": "abc-123", "alt": "broken-button.png" } }
                ]
            }
        ]
    });
    let rendered = runinator_jira::render_comment_body(Some(&body));
    assert!(rendered.contains("Please fix the layout, see this screenshot:"));
    assert!(rendered.contains("[image: broken-button.png]"));
}

#[test]
fn rejects_plain_string_comment_body() {
    let body = serde_json::json!("legacy comment");
    assert!(runinator_jira::render_comment_body(Some(&body)).is_empty());
}

#[test]
fn test_jira_provider_missing_base_url() {
    let provider = JiraProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "jira".into(),
        action_function: "search".into(),
        parameters: json!({
            "token": "test"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = provider.execute_service(
        request,
        None,
        runinator_platform::cancellation_token::CancellationToken::new(),
    );
    assert!(result.is_err());
}

#[test]
fn test_jira_search_placeholder_base_url_is_clear() {
    // a bad config value should produce a descriptive error, not "builder error".
    let provider = JiraProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "jira".into(),
        action_function: "search".into(),
        parameters: json!({
            "base_url": "<<insert here>>",
            "token": "test",
            "jql": "project = ABC",
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let err = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .expect_err("placeholder base_url should fail");
    let message = err.to_string();
    assert!(message.contains("jira.config"), "got: {message}");
    assert!(message.contains("<<insert here>>"), "got: {message}");
    assert!(!message.contains("builder error"), "got: {message}");
}

#[test]
fn test_jira_search_empty_base_url_is_clear() {
    let provider = JiraProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "jira".into(),
        action_function: "search".into(),
        parameters: json!({
            "base_url": "",
            "token": "test",
            "jql": "project = ABC",
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let err = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .expect_err("empty base_url should fail");
    let message = err.to_string();
    assert!(message.contains("jira base_url is empty"), "got: {message}");
}

#[test]
fn metadata_advertises_orchestration_safe_actions() {
    use runinator_models::orchestration::DeliverySemantics;

    let metadata = JiraProvider.metadata();
    for (name, semantics) in [
        ("ensure_comment", DeliverySemantics::Reconcilable),
        ("ensure_transition", DeliverySemantics::Reconcilable),
        ("search", DeliverySemantics::Idempotent),
        ("fetch", DeliverySemantics::Idempotent),
        ("comments", DeliverySemantics::Idempotent),
        ("poll", DeliverySemantics::Idempotent),
    ] {
        let action = metadata
            .actions
            .iter()
            .find(|action| action.function_name == name)
            .unwrap_or_else(|| panic!("{name} action is advertised"));
        assert_eq!(action.delivery_semantics, semantics);
    }
    for name in ["comment", "transition"] {
        let action = metadata
            .actions
            .iter()
            .find(|action| action.function_name == name)
            .unwrap_or_else(|| panic!("{name} action is advertised"));
        assert_eq!(action.delivery_semantics, DeliverySemantics::AtLeastOnce);
    }
}

#[test]
fn a_body_jira_returns_validates_even_when_it_carries_undeclared_keys() {
    // `fetch` hands back the jira issue itself rather than nesting it under `response`, so its
    // top level is whatever jira sends: `expand`, `id` and `self` sit beside `key` and `fields`,
    // and an expanded read adds more. the worker validates output against `results_type`, so a
    // closed struct failed the action on a key nobody chose to return.
    let provider = JiraProvider;
    let metadata = provider.metadata();
    let fetch = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "fetch")
        .expect("fetch action is advertised");
    assert!(fetch.open_results);

    let issue = json!({
        "expand": "renderedFields,names,schema",
        "id": "67924",
        "self": "https://example.atlassian.net/rest/api/3/issue/67924",
        "key": "SCORCH-12110",
        "fields": { "summary": "a ticket", "status": { "name": "Ready for Development" } }
    });
    assert!(fetch.results_type().validate_value(&issue.into()).is_ok());

    // an action that fully describes its output keeps the closed check
    let ensure = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "ensure_transition")
        .expect("ensure_transition action is advertised");
    assert!(!ensure.open_results);
    let unexpected = json!({ "changed": true, "surprise": 1 });
    assert!(
        ensure
            .results_type()
            .validate_value(&unexpected.into())
            .is_err()
    );
}
