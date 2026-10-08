//! Host authentication, normalization, polling, and lifecycle contracts.
use super::*;
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};

fn signature(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(body);
    format!(
        "sha256={}",
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn slack_signature(secret: &str, timestamp: i64, body: &[u8]) -> String {
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("v0:{timestamp}:").as_bytes());
    mac.update(body);
    format!(
        "v0={}",
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

#[test]
fn slack_thread_reply_is_verified_and_normalized_as_an_interaction_response() {
    let timestamp = chrono::Utc::now().timestamp();
    let body = br#"{"type":"event_callback","team_id":"T123","event_id":"Ev123","event":{"type":"message","user":"U123","text":"Please focus on the failing parser test","channel":"C123","ts":"1700.2","thread_ts":"1700.1"}}"#;
    let response = handle_slack_ingress(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::from([
                ("x-slack-request-timestamp".into(), timestamp.to_string()),
                (
                    "x-slack-signature".into(),
                    slack_signature("secret", timestamp, body),
                ),
            ]),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: json!({ "team_id": "T123" }),
            secrets: json!({ "signing_secret": "secret" }),
        },
        DEFAULT_BODY_LIMIT,
    );

    assert!(response.verified);
    assert_eq!(response.events[0].source, "slack:T123");
    assert_eq!(response.events[0].scope, "C123");
    assert_eq!(response.events[0].correlation_key, "1700.1");
    assert_eq!(response.events[0].event_type, "interaction_response");
    assert_eq!(
        response.events[0].payload["action_id"].as_str(),
        Some("steer")
    );
    assert_eq!(
        response.events[0].payload["actor_subject"].as_str(),
        Some("U123")
    );
}

#[test]
fn generic_webhook_verifies_and_normalizes_configured_identity() {
    let body = br#"{"delivery":"d-1","tenant":"acme","object":{"id":"42","revision":"abc"},"event":"changed","occurred_at":"2026-08-27T12:34:56Z","data":{"value":7},"origin":{"operation_key":"operation-1"}}"#;
    let response = handle_generic(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::from([(
                "x-runinator-signature".into(),
                signature("test-secret", body),
            )]),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: json!({
                "authentication": "hmac_sha256",
                "delivery_id_pointer": "/delivery",
                "scope_pointer": "/tenant",
                "correlation_pointer": "/object/id",
                "event_pointer": "/event",
                "occurred_at_pointer": "/occurred_at",
                "payload_pointer": "/data",
                "subject_revision_pointer": "/object/revision",
                "provenance_pointer": "/origin"
            }),
            secrets: json!({ "secret": "test-secret" }),
        },
        DEFAULT_BODY_LIMIT,
    );
    assert!(response.verified);
    assert_eq!(response.events[0].delivery_id, "d-1");
    assert_eq!(response.events[0].scope, "acme");
    assert_eq!(response.events[0].correlation_key, "42");
    assert_eq!(response.events[0].subject_revision.as_deref(), Some("abc"));
    assert_eq!(
        response.events[0].occurred_at.unwrap().to_rfc3339(),
        "2026-08-27T12:34:56+00:00"
    );
    assert_eq!(
        serde_json::to_value(&response.events[0].payload).unwrap(),
        json!({ "value": 7 })
    );
    assert_eq!(
        serde_json::to_value(&response.events[0].provenance).unwrap(),
        json!({ "operation_key": "operation-1" })
    );
}

#[test]
fn github_rejects_a_signature_for_different_bytes() {
    let body = br#"{"repository":{"id":1}}"#;
    let response = handle_github(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::from([
                (
                    "x-hub-signature-256".into(),
                    signature("secret", b"different"),
                ),
                ("x-github-delivery".into(), "delivery".into()),
                ("x-github-event".into(), "push".into()),
            ]),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: Value::Null,
            secrets: json!({ "secret": "secret" }),
        },
        DEFAULT_BODY_LIMIT,
    );
    assert!(!response.verified);
    assert!(response.events.is_empty());
}

#[test]
fn github_pr_and_check_events_share_a_correlation() {
    let pull_request_body = br#"{"repository":{"id":10},"pull_request":{"id":20,"head":{"sha":"abc"},"updated_at":"2026-08-27T12:00:00Z"}}"#;
    let check_body = br#"{"repository":{"id":10},"check_run":{"id":30,"head_sha":"abc","pull_requests":[{"id":20}],"completed_at":"2026-08-27T12:05:00Z"}}"#;
    let normalize = |body: &[u8], event: &str| {
        handle_github(
            AdapterRequest {
                method: "POST".into(),
                headers: BTreeMap::from([
                    ("x-hub-signature-256".into(), signature("secret", body)),
                    ("x-github-delivery".into(), format!("{event}-delivery")),
                    ("x-github-event".into(), event.into()),
                ]),
                body_base64: base64::engine::general_purpose::STANDARD.encode(body),
                configuration: Value::Null,
                secrets: json!({ "secret": "secret" }),
            },
            DEFAULT_BODY_LIMIT,
        )
    };
    let pull_request = normalize(pull_request_body, "pull_request");
    let check = normalize(check_body, "check_run");
    assert!(pull_request.verified && check.verified);
    assert_eq!(pull_request.events[0].scope, "github:repository:10");
    assert_eq!(pull_request.events[0].correlation_key, "pr:20");
    assert_eq!(
        check.events[0].correlation_key,
        pull_request.events[0].correlation_key
    );
    assert_eq!(check.events[0].subject_revision.as_deref(), Some("abc"));
}

#[test]
fn polled_conversation_comments_correlate_only_for_pull_requests() {
    let comment = |html_url: &str| json!({ "id": 7, "html_url": html_url });
    assert_eq!(
        github_comment_pull_number(&comment(
            "https://github.com/example-org/flint/pull/266#issuecomment-31"
        ))
        .as_deref(),
        Some("266")
    );
    // the issues endpoint also returns plain issue comments, which belong to no pull request
    // and must not be reported under a `pr-number:` correlation another mission may own.
    assert_eq!(
        github_comment_pull_number(&comment(
            "https://github.com/example-org/flint/issues/266#issuecomment-31"
        )),
        None
    );
    assert_eq!(
        github_comment_pull_number(&comment("https://github.com/example-org/flint/pull/abc")),
        None
    );
    assert_eq!(github_comment_pull_number(&json!({ "id": 7 })), None);
}

#[test]
fn polled_correlations_match_the_aliases_a_mission_publishes() {
    let pull_comment = json!({
        "id": 31,
        "html_url": "https://github.com/example-org/flint/pull/266#issuecomment-31"
    });
    assert_eq!(
        github_poll_correlation("issue_comment", "31", &pull_comment).as_deref(),
        Some("pr-number:266")
    );
    assert_eq!(
        github_poll_correlation("pull_request", "20", &json!({ "id": 20 })).as_deref(),
        Some("pr:20")
    );
    assert_eq!(
        github_poll_correlation(
            "workflow_run",
            "40",
            &json!({ "pull_requests": [{ "id": 20 }] })
        )
        .as_deref(),
        Some("pr:20")
    );
    assert_eq!(
        github_poll_correlation(
            "issue_comment",
            "31",
            &json!({ "html_url": "https://github.com/example-org/flint/issues/9" })
        ),
        None
    );
}

#[tokio::test]
async fn a_non_paginating_operation_is_refused_rather_than_walked() {
    // `Reviews` ignores `page`, so walking it returned ten identical pages, about a thousand
    // duplicate items, and then a page-budget failure that retained the checkpoint and stalled
    // the adapter permanently. the refusal costs one request and names the operation.
    let client = AsyncGitHubClient::cli(None, Duration::from_secs(1), DEFAULT_OUTPUT_LIMIT);
    let error = github_collect(
        &client,
        |_page| GitHubOperation::Reviews {
            repository: "owner/repo".into(),
            pull_number: "1".into(),
        },
        None,
        None,
        github_review_stamp,
    )
    .await
    .expect_err("an unpaginated operation must not be collected");
    assert!(error.message.contains("Reviews"), "{}", error.message);
    assert!(error.message.contains("not paginated"), "{}", error.message);
}

#[test]
fn a_paginated_operation_is_accepted_by_the_collector() {
    // the guard has to stay honest about the operations the poller actually walks.
    for operation in [
        GitHubOperation::PullRequests {
            repository: "owner/repo".into(),
            state: "all".into(),
            head: None,
            per_page: 100,
            page: 1,
        },
        GitHubOperation::RepositoryIssueComments {
            repository: "owner/repo".into(),
            per_page: 100,
            page: 1,
        },
        GitHubOperation::WorkflowRuns {
            repository: "owner/repo".into(),
            workflow_id: None,
            branch: None,
            event: None,
            status: None,
            per_page: Some(100),
            page: Some(1),
        },
        GitHubOperation::CheckRuns {
            repository: "owner/repo".into(),
            git_ref: "sha".into(),
            per_page: Some(100),
            page: Some(1),
        },
        GitHubOperation::Commits {
            repository: "owner/repo".into(),
            since: None,
            per_page: 100,
            page: 1,
        },
    ] {
        assert!(operation.paginates(), "{} must paginate", operation.name());
    }
    assert!(
        !GitHubOperation::Reviews {
            repository: "owner/repo".into(),
            pull_number: "1".into(),
        }
        .paginates()
    );
}

#[test]
fn a_review_stamp_reads_its_submission_time() {
    assert_eq!(
        github_review_stamp(&json!({ "submitted_at": "2026-08-27T12:00:00Z" })),
        canonical_poll_timestamp("2026-08-27T12:00:00Z")
    );
    assert!(github_review_stamp(&json!({ "id": 1 })).is_empty());
}

#[test]
fn github_review_and_pr_comment_events_route_back_to_the_pull_request() {
    let review_body = br#"{"repository":{"id":10},"pull_request":{"id":20,"head":{"sha":"abc"}},"review":{"submitted_at":"2026-08-27T12:05:00Z"}}"#;
    let comment_body = br#"{"repository":{"id":10},"issue":{"number":7,"pull_request":{"url":"https://api.github.test/pulls/7"}},"comment":{"created_at":"2026-08-27T12:06:00Z"}}"#;
    let normalize = |body: &[u8], event: &str| {
        handle_github(
            AdapterRequest {
                method: "POST".into(),
                headers: BTreeMap::from([
                    ("x-hub-signature-256".into(), signature("secret", body)),
                    ("x-github-delivery".into(), format!("{event}-delivery")),
                    ("x-github-event".into(), event.into()),
                ]),
                body_base64: base64::engine::general_purpose::STANDARD.encode(body),
                configuration: Value::Null,
                secrets: json!({ "secret": "secret" }),
            },
            DEFAULT_BODY_LIMIT,
        )
    };

    let review = normalize(review_body, "pull_request_review");
    let comment = normalize(comment_body, "issue_comment");
    assert_eq!(review.events[0].correlation_key, "pr:20");
    assert_eq!(review.events[0].subject_revision.as_deref(), Some("abc"));
    assert_eq!(comment.events[0].correlation_key, "pr-number:7");
    assert!(review.events[0].occurred_at.is_some());
    assert!(comment.events[0].occurred_at.is_some());
}

#[test]
fn github_polling_uses_the_same_stable_scope_and_correlation_as_webhooks() {
    let repository = json!({ "id": 10, "full_name": "octo/example" });
    assert_eq!(
        github_repository_id("octo/example", &repository).unwrap(),
        "10"
    );
    assert_eq!(
        github_poll_correlation("pull_request", "20", &json!({ "id": 20 })).as_deref(),
        Some("pr:20")
    );
    assert_eq!(
        github_poll_correlation(
            "workflow_run",
            "30",
            &json!({ "pull_requests": [{ "id": 20 }] }),
        )
        .as_deref(),
        Some("pr:20")
    );
}

#[tokio::test]
async fn liveness_is_unauthenticated_and_discloses_nothing() {
    // this endpoint exists so a container probe can check the sidecar without the host
    // credential being written into the pod spec. that only stays safe while it reports
    // nothing: `/health` keeps the catalog, plugin paths, and limits behind the bearer.
    let (status, body) = live().await;
    assert_eq!(status, StatusCode::OK);
    let body = body.0;
    assert_eq!(body, json!({ "status": "ok" }));
    for leaked in ["plugin_paths", "limits", "kinds", "healthy"] {
        assert!(
            body.get(leaked).is_none(),
            "liveness must not disclose {leaked}; it is served without authentication"
        );
    }
}

#[tokio::test]
async fn generic_builtin_poll_preserves_checkpoint_and_retry_on_failure() {
    let request = AdapterPollRequest {
        configuration: Value::Null,
        secrets: Value::Null,
        checkpoint: json!({ "cursor": "old" }),
        initialize: false,
    };
    let response = run_builtin_poll(request, |_| {
        Box::pin(async {
            Err(PollError {
                message: "limited".into(),
                retry_after_seconds: Some(17),
            })
        })
    })
    .await;
    assert_eq!(response.checkpoint, json!({ "cursor": "old" }));
    assert_eq!(response.retry_after_seconds, Some(17));
    assert_eq!(response.error.as_deref(), Some("limited"));
}

#[test]
fn jira_checkpoint_is_bounded_relatively_so_no_timezone_can_shift_it() {
    // an absolute JQL timestamp is read in the jira account's timezone while the checkpoint is
    // utc, so the bound is expressed as an offset from now instead. two checkpoints an hour
    // apart must therefore differ by about an hour of lookback, whatever zone either side is in.
    let recent = chrono::Utc::now() - chrono::TimeDelta::minutes(30);
    let bound = jira_relative_bound(&recent.to_rfc3339()).expect("a bound for a valid stamp");
    let minutes: i64 = bound
        .trim_start_matches('-')
        .trim_end_matches('m')
        .parse()
        .expect("relative minutes");
    assert!(
        (33..=38).contains(&minutes),
        "expected ~30m plus the skew margin, got {bound}"
    );

    // the same instant written in a non-utc offset must produce the same lookback.
    let offset = recent.with_timezone(&chrono::FixedOffset::east_opt(5 * 3600).unwrap());
    assert_eq!(jira_relative_bound(&offset.to_rfc3339()), Some(bound));

    assert_eq!(jira_relative_bound("not a timestamp"), None);
}

#[test]
fn jira_lookback_is_clamped_to_the_supported_window() {
    let ancient = chrono::Utc::now() - chrono::TimeDelta::days(365);
    assert_eq!(
        jira_relative_bound(&ancient.to_rfc3339()),
        Some(format!("-{JIRA_MAX_LOOKBACK_MINUTES}m"))
    );
}

#[test]
fn jira_identity_includes_the_instance_and_project() {
    let body = br#"{"timestamp":1787832000000,"webhookEvent":"jira:issue_updated","issue":{"id":"20","fields":{"project":{"id":"10"}}}}"#;
    let response = handle_jira(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::from([
                ("authorization".into(), "Bearer secret".into()),
                ("x-atlassian-webhook-identifier".into(), "delivery".into()),
            ]),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: json!({ "instance_id": "acme.atlassian.net" }),
            secrets: json!({ "secret": "secret" }),
        },
        DEFAULT_BODY_LIMIT,
    );
    assert!(response.verified);
    assert_eq!(response.events[0].event_type, "issue_updated");
    assert_eq!(
        response.events[0].scope,
        "jira:acme.atlassian.net:project:10"
    );
    assert_eq!(response.events[0].correlation_key, "issue:20");
    assert!(response.events[0].occurred_at.is_some());
}

#[test]
fn jira_routing_scope_admits_one_mission_per_instance_issue() {
    let body = br#"{"timestamp":1787832000000,"webhookEvent":"jira:issue_updated","issue":{"id":"20","fields":{"project":{"id":"10"}}}}"#;
    let response = handle_jira(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::from([
                ("authorization".into(), "Bearer secret".into()),
                ("x-atlassian-webhook-identifier".into(), "delivery".into()),
            ]),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: json!({
                "instance_id": "acme.atlassian.net",
                "routing_scope": "mission.sdlc",
                "sdlc_profile": {
                    "repository": { "name": "service" },
                    "extensions": {
                        "release_train": "weekly",
                        "compliance": { "framework": "soc2" }
                    }
                }
            }),
            secrets: json!({ "secret": "secret" }),
        },
        DEFAULT_BODY_LIMIT,
    );

    assert!(response.verified);
    assert_eq!(response.events[0].scope, "mission.sdlc");
    assert_eq!(
        response.events[0].correlation_key,
        "jira:acme.atlassian.net:issue:20"
    );
    assert_eq!(
        response.events[0]
            .payload
            .pointer("/profile/repository/name"),
        Some(&json!("service").into())
    );
    assert_eq!(
        response.events[0]
            .payload
            .pointer("/profile/extensions/compliance/framework"),
        Some(&json!("soc2").into())
    );
}

#[test]
fn provider_markers_are_normalized_as_operation_provenance() {
    for marker in [
        "<!-- runinator-operation:operation-42 -->",
        "[runinator-operation:operation-42]",
    ] {
        assert_eq!(
            extract_runinator_operation_key(&json!({ "body": marker })).as_deref(),
            Some("operation-42")
        );
    }
}

#[test]
fn builtins_enforce_the_configured_body_limit() {
    let body = br#"{"delivery":"d-1"}"#;
    let response = handle_generic(
        AdapterRequest {
            method: "POST".into(),
            headers: BTreeMap::new(),
            body_base64: base64::engine::general_purpose::STANDARD.encode(body),
            configuration: Value::Null,
            secrets: Value::Null,
        },
        body.len() - 1,
    );
    assert!(!response.verified);
    assert!(response.events.is_empty());
    assert!(
        response
            .errors
            .iter()
            .any(|error| error.contains("JSON body"))
    );
}

#[test]
fn builtins_publish_typed_configuration_and_setup_guidance() {
    let generic = generic_metadata();
    let authentication = generic
        .fields
        .iter()
        .find(|field| field.name == "authentication")
        .unwrap();
    assert_eq!(
        authentication.value_type,
        RuninatorType::Enum(vec!["hmac_sha256".into(), "bearer".into()])
    );
    assert!(!generic.setup_instructions.is_empty());
    let jira = jira_metadata();
    assert!(!jira.setup_instructions.is_empty());
    assert_eq!(
        jira.polling_authentication,
        vec![AdapterAuthenticationKind::Secrets]
    );
    assert_eq!(jira.polling_secret_fields[0].name, "api_token");
    let github = github_metadata();
    assert!(!github.setup_instructions.is_empty());
    assert_eq!(
        github.polling_authentication,
        vec![
            AdapterAuthenticationKind::ExecutionProfile,
            AdapterAuthenticationKind::Secrets,
        ]
    );
    assert_eq!(github.polling_secret_fields[0].name, "access_token");
    assert_eq!(github.execution_profile_scopes, vec!["github"]);
}
