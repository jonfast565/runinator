mod errors;
mod helpers;
mod params;

use std::sync::Arc;
use std::time::Duration;

use runinator_github::{GitHubClient, GitHubOperation};
use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};
use serde_json::{Value, json};

use helpers::{
    checks_summary_response, exact_revision_checks_summary_response, first_pull_number,
    json_response, marked_pull_body, operation_key, parse_params, read_all_comments,
};
use params::{
    AddAssigneesParams, AddCommentParams, CheckRunParams, CreatePrParams, DispatchParams,
    EnsureCommentParams, ExactRevisionParams, IssueNumberParams, MergePrParams, PrNumberParams,
    RefParams, RequestReviewersParams, WorkflowRunParams, WorkflowRunsParams,
};

#[cfg(test)]
pub(crate) use helpers::summarize_check_runs;

#[derive(Clone)]
pub struct GitHubProvider;

impl Provider for GitHubProvider {
    fn name(&self) -> String {
        "github".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::github::metadata()
    }

    fn execute_service(
        &self,
        mut request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let supplied_token = request
            .parameters
            .get("token")
            .and_then(runinator_models::value::Value::as_str)
            .is_some_and(|value| !value.trim().is_empty());
        match (supplied_token, request.execution_profile.as_ref()) {
            (true, Some(_)) => return Err(errors::CONFLICTING_AUTHENTICATION.bare()),
            // no stored token and no profile: fall back to the gh login on the executing machine.
            // that is the personal operating profile's only credential source, and a deployment
            // without one still fails, just from gh rather than ahead of it.
            (false, profile) => {
                let token = runinator_provider_github_cli::resolve_auth_token(
                    profile,
                    Duration::from_secs(request.timeout_secs.max(1) as u64),
                )
                .map_err(|error| {
                    errors::MISSING_AUTHENTICATION
                        .error(format!("no token, execution profile, or gh login: {error}"))
                })?;
                let mut parameters = serde_json::to_value(&request.parameters)?;
                let object = parameters.as_object_mut().ok_or_else(|| {
                    errors::INVALID_PARAMS.error("github parameters must be an object")
                })?;
                object.insert("token".into(), Value::String(token));
                request.parameters = serde_json::from_value(parameters)?;
            }
            (true, None) => {}
        }
        let function = request.action_function.as_str();
        let token = request
            .parameters
            .get("token")
            .and_then(runinator_models::value::Value::as_str)
            .unwrap_or_default();
        let client = GitHubClient::http(
            token,
            Duration::from_secs(request.timeout_secs.max(1) as u64),
        )
        .map_err(github_error)?;
        let response = match function {
            "create_or_update_pr" | "create_pr" | "ensure_pr" => {
                let p: CreatePrParams = parse_params(&request)?;
                let repository = p.base.repository();
                let body = if function == "ensure_pr" {
                    let operation_key = operation_key(p.operation_key, &request)?;
                    marked_pull_body(p.body.as_deref().unwrap_or_default(), &operation_key)
                } else {
                    p.body.unwrap_or_default()
                };
                let head = if p.head.contains(':') {
                    p.head.clone()
                } else {
                    format!("{}:{}", p.base.owner, p.head)
                };
                let existing = github_call(
                    &client,
                    GitHubOperation::PullRequests {
                        repository: repository.clone(),
                        state: "open".into(),
                        head: Some(head),
                        per_page: 100,
                        page: 1,
                    },
                )?;
                if let Some(number) = first_pull_number(&existing) {
                    github_call(
                        &client,
                        GitHubOperation::UpdatePull {
                            repository,
                            number,
                            title: p.title,
                            base: p.base_branch.unwrap_or_else(|| "main".into()),
                            body,
                        },
                    )?
                } else {
                    github_call(
                        &client,
                        GitHubOperation::CreatePull {
                            repository,
                            title: p.title,
                            head: p.head,
                            base: p.base_branch.unwrap_or_else(|| "main".into()),
                            body,
                        },
                    )?
                }
            }
            "read_reviews" | "reviews" => {
                let p: PrNumberParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::Reviews {
                        repository: p.base.repository(),
                        pull_number: p.pull_number,
                    },
                )?
            }
            "merge_pull_request" | "merge_pr" => {
                let p: MergePrParams = parse_params(&request)?;
                let mut body = serde_json::Map::new();
                body.insert(
                    "merge_method".into(),
                    json!(p.merge_method.as_deref().unwrap_or("squash")),
                );
                if let Some(commit_title) = p.commit_title {
                    body.insert("commit_title".into(), json!(commit_title));
                }
                if let Some(commit_message) = p.commit_message {
                    body.insert("commit_message".into(), json!(commit_message));
                }
                if let Some(sha) = p.sha {
                    body.insert("sha".into(), json!(sha));
                }
                github_call(
                    &client,
                    GitHubOperation::MergePull {
                        repository: p.base.repository(),
                        pull_number: p.pull_number,
                        body: Value::Object(body),
                    },
                )?
            }
            "read_issue_comments" | "comments" => {
                let p: IssueNumberParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::IssueComments {
                        repository: p.base.repository(),
                        issue_number: p.issue_number,
                        per_page: 100,
                        page: 1,
                    },
                )?
            }
            "add_comment" => {
                let p: AddCommentParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::AddComment {
                        repository: p.base.repository(),
                        issue_number: p.issue_number,
                        body: p.body,
                    },
                )?
            }
            "ensure_comment" => {
                let p: EnsureCommentParams = parse_params(&request)?;
                let operation_key = operation_key(p.operation_key, &request)?;
                let marker = format!("<!-- runinator-operation:{operation_key} -->");
                let repository = p.base.repository();
                let comments = read_all_comments(&client, &repository, &p.issue_number)?;
                if let Some(comment) = comments.iter().find(|comment| {
                    comment
                        .get("body")
                        .and_then(Value::as_str)
                        .is_some_and(|body| body.contains(&marker))
                }) {
                    return Ok(TaskExecutionResult { message: Some("github comment already existed".into()), output_json: Some(json!({ "created": false, "operation_key": operation_key, "comment": comment }).into()), chunks: Vec::new(), artifacts: Vec::new() });
                }
                let comment = github_call(
                    &client,
                    GitHubOperation::AddComment {
                        repository,
                        issue_number: p.issue_number,
                        body: format!("{}\n\n{}", p.body, marker),
                    },
                )?;
                return Ok(TaskExecutionResult {
                    message: Some("github comment created".into()),
                    output_json: Some(
                        json!({
                            "created": true,
                            "operation_key": operation_key,
                            "comment": comment
                        })
                        .into(),
                    ),
                    chunks: Vec::new(),
                    artifacts: Vec::new(),
                });
            }
            "request_reviewers" => {
                let p: RequestReviewersParams = parse_params(&request)?;
                if p.reviewers.is_empty() && p.team_reviewers.is_empty() {
                    return Err(errors::MISSING_REVIEWERS.bare());
                }
                github_call(
                    &client,
                    GitHubOperation::RequestReviewers {
                        repository: p.base.repository(),
                        pull_number: p.pull_number,
                        reviewers: p.reviewers,
                        team_reviewers: p.team_reviewers,
                    },
                )?
            }
            "add_assignees" => {
                let p: AddAssigneesParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::AddAssignees {
                        repository: p.base.repository(),
                        issue_number: p.issue_number,
                        assignees: p.assignees,
                    },
                )?
            }
            "read_checks" | "checks" => {
                let p: RefParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::CheckRuns {
                        repository: p.base.repository(),
                        git_ref: p.git_ref,
                        per_page: None,
                        page: None,
                    },
                )?
            }
            "checks_summary" => {
                let p: RefParams = parse_params(&request)?;
                let response = github_call(
                    &client,
                    GitHubOperation::CheckRuns {
                        repository: p.base.repository(),
                        git_ref: p.git_ref,
                        per_page: None,
                        page: None,
                    },
                )?;
                return checks_summary_response(response);
            }
            "exact_revision_check_summary" => {
                let p: ExactRevisionParams = parse_params(&request)?;
                let response = github_call(
                    &client,
                    GitHubOperation::CheckRuns {
                        repository: p.base.repository(),
                        git_ref: p.revision.clone(),
                        per_page: Some(100),
                        page: None,
                    },
                )?;
                return exact_revision_checks_summary_response(response, &p.revision);
            }
            "dispatch_workflow" | "dispatch" => {
                let p: DispatchParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::DispatchWorkflow {
                        repository: p.base.repository(),
                        workflow_id: p.workflow_id,
                        git_ref: p.git_ref,
                        inputs: p.inputs.unwrap_or_else(|| json!({})),
                    },
                )?
            }
            "poll_workflow_runs" | "workflow_runs" => {
                let p: WorkflowRunsParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::WorkflowRuns {
                        repository: p.base.repository(),
                        workflow_id: p.workflow_id,
                        branch: p.branch,
                        event: p.event,
                        status: p.status,
                        per_page: None,
                        page: None,
                    },
                )?
            }
            "rerun_workflow" => {
                let p: WorkflowRunParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::RerunWorkflow {
                        repository: p.base.repository(),
                        run_id: p.run_id,
                    },
                )?
            }
            "rerequest_check" => {
                let p: CheckRunParams = parse_params(&request)?;
                github_call(
                    &client,
                    GitHubOperation::RerequestCheck {
                        repository: p.base.repository(),
                        check_run_id: p.check_run_id,
                    },
                )?
            }
            other => {
                return Err(errors::UNSUPPORTED_ACTION.error(other));
            }
        };
        json_response(response)
    }
}

fn github_error(error: runinator_github::errors::GitHubError) -> SendableError {
    error.descriptor().error(error.detail())
}

fn github_call(client: &GitHubClient, operation: GitHubOperation) -> Result<Value, SendableError> {
    client.execute(operation).map_err(github_error)
}

#[cfg(test)]
mod tests;
