#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "jira".into(),
        actions: {
            let mut actions = vec![
                ActionMetadata::new("search", "Search Jira issues using JQL")
                    .with_parameters(vec![
                        base_param(),
                        token_param(),
                        email_param(),
                        ParameterMetadata::required("jql", RuninatorType::String),
                    ])
                    .with_results(jira_results())
                    .with_open_results()
                    .with_delivery_semantics(DeliverySemantics::Idempotent),
                ActionMetadata::new("fetch", "Fetch a single Jira issue by key")
                    .with_parameters(vec![
                        base_param(),
                        token_param(),
                        email_param(),
                        issue_key_param(),
                    ])
                    .with_results(jira_results())
                    .with_open_results()
                    .with_delivery_semantics(DeliverySemantics::Idempotent),
                ActionMetadata::new("comment", "Add a comment to a Jira issue")
                    .with_parameters(vec![
                        base_param(),
                        token_param(),
                        email_param(),
                        issue_key_param(),
                        ParameterMetadata::required("body", RuninatorType::String),
                    ])
                    .with_results(jira_results())
                    .with_open_results(),
                ActionMetadata::new(
                    "ensure_comment",
                    "Ensure a provenance-marked comment exists on a Jira issue",
                )
                .with_parameters(vec![
                    base_param(),
                    token_param(),
                    email_param(),
                    issue_key_param(),
                    ParameterMetadata::required("body", RuninatorType::String),
                    ParameterMetadata::optional("operation_key", RuninatorType::String),
                ])
                .with_results(vec![
                    runinator_models::providers::ResultMetadata::new(
                        "created",
                        RuninatorType::Boolean,
                    ),
                    runinator_models::providers::ResultMetadata::new(
                        "operation_key",
                        RuninatorType::String,
                    ),
                    runinator_models::providers::ResultMetadata::new("comment", RuninatorType::Any),
                ])
                .with_delivery_semantics(DeliverySemantics::Reconcilable),
                ActionMetadata::new(
                    "comments",
                    "Fetch and parse Jira issue comments (with images) for AI",
                )
                .with_parameters(vec![
                    base_param(),
                    token_param(),
                    email_param(),
                    issue_key_param(),
                    ParameterMetadata::optional("download_dir", RuninatorType::String),
                ])
                .with_results(comments_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
                ActionMetadata::new("transition", "Transition a Jira issue to a new status")
                    .with_parameters(vec![
                        base_param(),
                        token_param(),
                        email_param(),
                        issue_key_param(),
                        ParameterMetadata::required("transition_id", RuninatorType::String),
                    ])
                    .with_results(jira_results())
                    .with_open_results(),
                ActionMetadata::new(
                    "ensure_transition",
                    "Transition a Jira issue only when it has not reached the target status",
                )
                .with_parameters(vec![
                    base_param(),
                    token_param(),
                    email_param(),
                    issue_key_param(),
                    ParameterMetadata::required("transition_id", RuninatorType::String),
                    ParameterMetadata::required("target_status", RuninatorType::String),
                    ParameterMetadata::optional("operation_key", RuninatorType::String),
                ])
                .with_results(vec![
                    runinator_models::providers::ResultMetadata::new(
                        "changed",
                        RuninatorType::Boolean,
                    ),
                    runinator_models::providers::ResultMetadata::new(
                        "operation_key",
                        RuninatorType::String,
                    ),
                    runinator_models::providers::ResultMetadata::new("status", RuninatorType::Any),
                    runinator_models::providers::ResultMetadata::new(
                        "response",
                        RuninatorType::Any,
                    ),
                ])
                .with_delivery_semantics(DeliverySemantics::Reconcilable),
                ActionMetadata::new("poll", "Poll the status of a Jira issue")
                    .with_parameters(vec![
                        base_param(),
                        token_param(),
                        email_param(),
                        issue_key_param(),
                    ])
                    .with_results(jira_results())
                    .with_open_results()
                    .with_delivery_semantics(DeliverySemantics::Idempotent),
            ];
            for action in &mut actions {
                action.authentication = Some(ActionAuthenticationMetadata::required(vec![
                    ActionAuthenticationAlternative::secrets(["token"]),
                ]));
            }
            actions
        },
        metadata: ProviderRuntimeMetadata {
            credential_scopes: vec!["jira".into()],
            contract: None,
            execution_profile: Default::default(),
        },
    }
}

pub fn base_param() -> ParameterMetadata {
    ParameterMetadata::required("base_url", RuninatorType::String)
}

pub fn token_param() -> ParameterMetadata {
    ParameterMetadata::required("token", RuninatorType::String).secret()
}

pub fn email_param() -> ParameterMetadata {
    ParameterMetadata::optional("email", RuninatorType::String)
}

pub fn jira_results() -> Vec<ResultMetadata> {
    let status_type =
        RuninatorType::open_structure([("name", RuninatorType::String)], RuninatorType::Any);
    let fields_type = RuninatorType::open_structure(
        [
            ("summary", RuninatorType::String),
            ("status", status_type.clone()),
        ],
        RuninatorType::Any,
    );
    let issue_type = RuninatorType::open_structure(
        [
            ("key", RuninatorType::String),
            ("fields", fields_type.clone()),
        ],
        RuninatorType::Any,
    );
    vec![
        ResultMetadata::new("issues", RuninatorType::array(issue_type))
            .with_description("Jira issues returned by search."),
        ResultMetadata::new("key", RuninatorType::String)
            .with_description("Jira issue key returned by issue-oriented APIs."),
        ResultMetadata::new("fields", fields_type).with_description("Selected Jira issue fields."),
        ResultMetadata::new("response", RuninatorType::Any)
            .with_description("Raw Jira API response body."),
    ]
}

pub fn issue_key_param() -> ParameterMetadata {
    ParameterMetadata::required("key", RuninatorType::String)
}

pub fn comments_results() -> Vec<ResultMetadata> {
    let comment_type = RuninatorType::open_structure(
        [
            ("id", RuninatorType::String),
            ("author", RuninatorType::String),
            ("created", RuninatorType::String),
            ("text", RuninatorType::String),
        ],
        RuninatorType::Any,
    );
    let image_type = RuninatorType::open_structure(
        [
            ("filename", RuninatorType::String),
            ("mime_type", RuninatorType::String),
            ("source_url", RuninatorType::String),
            ("path", RuninatorType::String),
        ],
        RuninatorType::Any,
    );
    vec![
        ResultMetadata::new("text", RuninatorType::String).with_description(
            "All comments rendered to plain text, ready to feed to an AI prompt.",
        ),
        ResultMetadata::new("comments", RuninatorType::array(comment_type))
            .with_description("Parsed comments with author, timestamp, and rendered text."),
        ResultMetadata::new("images", RuninatorType::array(image_type)).with_description(
            "Image attachments downloaded for AI consumption, with local file paths.",
        ),
        ResultMetadata::new("comment_count", RuninatorType::Integer)
            .with_description("Number of comments returned."),
        ResultMetadata::new("image_count", RuninatorType::Integer)
            .with_description("Number of image attachments downloaded."),
    ]
}
