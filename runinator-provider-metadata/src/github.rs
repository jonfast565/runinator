#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "github".into(),
        actions: vec![
            ActionMetadata::new("create_pr", "Create or update a pull request by head")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("title", RuninatorType::String),
                    ParameterMetadata::required("head", RuninatorType::String),
                    ParameterMetadata::optional("base_branch", RuninatorType::String)
                        .with_default(json!("main")),
                    ParameterMetadata::optional("body", RuninatorType::String),
                    ParameterMetadata::optional("operation_key", RuninatorType::String),
                ])
                .with_results(pull_request_results())
                .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new(
                "ensure_pr",
                "Ensure one open pull request exists for a head",
            )
            .with_parameters(vec![
                auth_param(),
                repo_owner_param(),
                repo_param(),
                ParameterMetadata::required("title", RuninatorType::String),
                ParameterMetadata::required("head", RuninatorType::String),
                ParameterMetadata::optional("base_branch", RuninatorType::String)
                    .with_default(json!("main")),
                ParameterMetadata::optional("body", RuninatorType::String),
            ])
            .with_results(pull_request_results())
            .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new("reviews", "Read pull request reviews")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("pull_number", RuninatorType::String),
                ])
                .with_results(json_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("merge_pr", "Merge a pull request")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("pull_number", RuninatorType::String),
                    ParameterMetadata::optional(
                        "merge_method",
                        RuninatorType::Enum(vec![
                            json!("merge").into(),
                            json!("squash").into(),
                            json!("rebase").into(),
                        ]),
                    )
                    .with_default(json!("squash")),
                    ParameterMetadata::optional("commit_title", RuninatorType::String),
                    ParameterMetadata::optional("commit_message", RuninatorType::String),
                    ParameterMetadata::optional("sha", RuninatorType::String),
                ])
                .with_results(json_results()),
            ActionMetadata::new("comments", "Read issue or PR comments")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("issue_number", RuninatorType::String),
                ])
                .with_results(json_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("add_comment", "Add a comment to an issue or pull request")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("issue_number", RuninatorType::String),
                    ParameterMetadata::required("body", RuninatorType::String),
                ])
                .with_results(json_results()),
            ActionMetadata::new(
                "ensure_comment",
                "Ensure a provenance-marked comment exists on an issue or pull request",
            )
            .with_parameters(vec![
                auth_param(),
                repo_owner_param(),
                repo_param(),
                ParameterMetadata::required("issue_number", RuninatorType::String),
                ParameterMetadata::required("body", RuninatorType::String),
                ParameterMetadata::optional("operation_key", RuninatorType::String),
            ])
            .with_results(vec![
                ResultMetadata::new("created", RuninatorType::Boolean),
                ResultMetadata::new("operation_key", RuninatorType::String),
                ResultMetadata::new("comment", RuninatorType::Any),
            ])
            .with_delivery_semantics(DeliverySemantics::Reconcilable),
            ActionMetadata::new("request_reviewers", "Request reviewers on a pull request")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("pull_number", RuninatorType::String),
                    ParameterMetadata::optional(
                        "reviewers",
                        RuninatorType::array(RuninatorType::String),
                    ),
                    ParameterMetadata::optional(
                        "team_reviewers",
                        RuninatorType::array(RuninatorType::String),
                    ),
                ])
                .with_results(json_results()),
            ActionMetadata::new("add_assignees", "Add assignees to an issue or pull request")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("issue_number", RuninatorType::String),
                    ParameterMetadata::required(
                        "assignees",
                        RuninatorType::array(RuninatorType::String),
                    ),
                ])
                .with_results(json_results()),
            ActionMetadata::new("checks", "Read check runs for a reference")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("ref", RuninatorType::String),
                ])
                .with_results(json_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("checks_summary", "Summarize check runs for a reference")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("ref", RuninatorType::String),
                ])
                .with_results(vec![
                    ResultMetadata::new("status", RuninatorType::String),
                    ResultMetadata::new("passed", RuninatorType::Integer),
                    ResultMetadata::new("pending", RuninatorType::Integer),
                    ResultMetadata::new("failed", RuninatorType::Integer),
                    ResultMetadata::new("total", RuninatorType::Integer),
                    ResultMetadata::new("raw", RuninatorType::Any),
                ])
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new(
                "exact_revision_check_summary",
                "Summarize check runs and reject results for any other revision",
            )
            .with_parameters(vec![
                auth_param(),
                repo_owner_param(),
                repo_param(),
                ParameterMetadata::required("revision", RuninatorType::String),
            ])
            .with_results(vec![
                ResultMetadata::new("revision", RuninatorType::String),
                ResultMetadata::new("status", RuninatorType::String),
                ResultMetadata::new("passed", RuninatorType::Integer),
                ResultMetadata::new("pending", RuninatorType::Integer),
                ResultMetadata::new("failed", RuninatorType::Integer),
                ResultMetadata::new("total", RuninatorType::Integer),
                ResultMetadata::new("raw", RuninatorType::Any),
            ])
            .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("dispatch", "Dispatch a workflow run")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("workflow_id", RuninatorType::String),
                    ParameterMetadata::required("ref", RuninatorType::String),
                    ParameterMetadata::optional(
                        "inputs",
                        RuninatorType::map(RuninatorType::String),
                    ),
                ])
                .with_results(json_results()),
            ActionMetadata::new("workflow_runs", "List actions workflow runs")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::optional("branch", RuninatorType::String),
                    ParameterMetadata::optional("event", RuninatorType::String),
                    ParameterMetadata::optional("status", RuninatorType::String),
                    ParameterMetadata::optional("workflow_id", RuninatorType::String),
                ])
                .with_results(json_results())
                .with_delivery_semantics(DeliverySemantics::Idempotent),
            ActionMetadata::new("rerun_workflow", "Rerun a GitHub Actions workflow run")
                .with_parameters(vec![
                    auth_param(),
                    repo_owner_param(),
                    repo_param(),
                    ParameterMetadata::required("run_id", RuninatorType::String),
                ])
                .with_results(json_results()),
            ActionMetadata::new(
                "rerequest_check",
                "Request that a GitHub check run execute again",
            )
            .with_parameters(vec![
                auth_param(),
                repo_owner_param(),
                repo_param(),
                ParameterMetadata::required("check_run_id", RuninatorType::String),
            ])
            .with_results(json_results()),
        ]
        .into_iter()
        .map(with_github_authentication)
        .collect(),
        metadata: ProviderRuntimeMetadata {
            credential_scopes: vec!["github".into()],
            contract: None,
            execution_profile: ExecutionProfileSupport::Subprocess,
        },
    }
}

pub fn auth_param() -> ParameterMetadata {
    ParameterMetadata::optional("token", RuninatorType::String).secret()
}

pub fn repo_owner_param() -> ParameterMetadata {
    ParameterMetadata::required("owner", RuninatorType::String)
}

pub fn repo_param() -> ParameterMetadata {
    ParameterMetadata::required("repo", RuninatorType::String)
}

pub fn pull_request_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("number", RuninatorType::Integer)
            .with_description("Pull request number."),
        ResultMetadata::new("html_url", RuninatorType::String)
            .with_description("Pull request web URL."),
        ResultMetadata::new(
            "head",
            RuninatorType::open_structure(
                [
                    ("sha", RuninatorType::String),
                    ("ref", RuninatorType::String),
                ],
                RuninatorType::Any,
            ),
        )
        .with_description("Pull request head reference."),
        ResultMetadata::new("response", RuninatorType::Any)
            .with_description("Raw GitHub API response body."),
    ]
}

pub fn json_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("response", RuninatorType::Any)
            .with_description("Raw GitHub API response body."),
    ]
}

fn with_github_authentication(mut action: ActionMetadata) -> ActionMetadata {
    action.authentication = Some(ActionAuthenticationMetadata::required(vec![
        ActionAuthenticationAlternative::secrets(["token"]),
        ActionAuthenticationAlternative::ExecutionProfile,
        ActionAuthenticationAlternative::LocalMachine,
    ]));
    action
}
