use runinator_github::{GitHubClient, GitHubOperation};
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_provider_support::polling::{PollPage, poll_pages};
use serde_json::{Value, json};

use crate::errors::REVISION_MISMATCH;

runinator_provider_support::provider_parse_params!(crate::errors::INVALID_PARAMS);

pub(crate) fn first_pull_number(value: &Value) -> Option<i64> {
    value
        .as_array()
        .and_then(|items| items.first())
        .and_then(|item| item.get("number"))
        .and_then(Value::as_i64)
}

pub(crate) fn checks_summary_response(raw: Value) -> Result<TaskExecutionResult, SendableError> {
    let summary = summarize_check_runs(raw);
    Ok(TaskExecutionResult {
        message: Some("github checks summary completed".into()),
        output_json: Some(summary.into()),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

pub(crate) fn exact_revision_checks_summary_response(
    raw: Value,
    expected_revision: &str,
) -> Result<TaskExecutionResult, SendableError> {
    let mismatched = raw
        .get("check_runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|run| run.get("head_sha").and_then(Value::as_str))
        .find(|head_sha| *head_sha != expected_revision);
    if let Some(actual) = mismatched {
        return Err(
            REVISION_MISMATCH.error(format!("expected {expected_revision}, received {actual}"))
        );
    }
    let mut summary = summarize_check_runs(raw);
    if let Value::Object(fields) = &mut summary {
        fields.insert("revision".into(), json!(expected_revision));
    }
    Ok(TaskExecutionResult {
        message: Some(format!(
            "github checks summary completed for {expected_revision}"
        )),
        output_json: Some(summary.into()),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

pub(crate) fn summarize_check_runs(raw: Value) -> Value {
    let mut passed = 0;
    let mut pending = 0;
    let mut failed = 0;
    let check_runs = raw
        .get("check_runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();

    for run in check_runs {
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let conclusion = run
            .get("conclusion")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(
            conclusion,
            "failure" | "timed_out" | "cancelled" | "action_required"
        ) {
            failed += 1;
            continue;
        }
        if status != "completed" || conclusion.is_empty() {
            pending += 1;
            continue;
        }
        if matches!(conclusion, "success" | "neutral" | "skipped") {
            passed += 1;
        } else {
            failed += 1;
        }
    }

    let status = if failed > 0 {
        "failed"
    } else if pending > 0 || check_runs.is_empty() {
        "pending"
    } else {
        "passed"
    };

    json!({
        "status": status,
        "passed": passed,
        "pending": pending,
        "failed": failed,
        "total": check_runs.len(),
        "raw": raw
    })
}

pub(crate) fn json_response(output: Value) -> Result<TaskExecutionResult, SendableError> {
    Ok(TaskExecutionResult {
        message: Some("github action completed".into()),
        output_json: Some(output.into()),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

pub(crate) fn auth_param() -> ParameterMetadata {
    ParameterMetadata::optional("token", RuninatorType::String).secret()
}

pub(crate) fn repo_owner_param() -> ParameterMetadata {
    ParameterMetadata::required("owner", RuninatorType::String)
}

pub(crate) fn repo_param() -> ParameterMetadata {
    ParameterMetadata::required("repo", RuninatorType::String)
}

pub(crate) fn json_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("response", RuninatorType::Any)
            .with_description("Raw GitHub API response body."),
    ]
}

pub(crate) fn pull_request_results() -> Vec<ResultMetadata> {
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

pub(crate) fn operation_key(
    explicit: Option<String>,
    request: &ProviderExecutionRequest,
) -> Result<String, SendableError> {
    explicit
        .or_else(|| request.idempotency_key.clone())
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| crate::errors::MISSING_OPERATION_KEY.bare())
}

pub(crate) fn marked_pull_body(body: &str, operation_key: &str) -> String {
    let marker = format!("<!-- runinator-operation:{operation_key} -->");
    if body.contains(&marker) {
        return body.to_string();
    }
    if body.is_empty() {
        return marker;
    }
    format!("{body}\n\n{marker}")
}

pub(crate) fn read_all_comments(
    client: &GitHubClient,
    repository: &str,
    issue_number: &str,
) -> Result<Vec<Value>, SendableError> {
    poll_pages(
        Some(1u32),
        usize::MAX,
        |page| {
            let page = page.unwrap_or(1);
            let value = crate::github_call(
                client,
                GitHubOperation::IssueComments {
                    repository: repository.to_string(),
                    issue_number: issue_number.to_string(),
                    per_page: 100,
                    page,
                },
            )?;
            let items = value.as_array().cloned().unwrap_or_default();
            let next_cursor = (items.len() == 100).then_some(page + 1);
            Ok::<_, SendableError>(PollPage { items, next_cursor })
        },
        |limit| crate::errors::HTTP_ERROR.error(format!("comment pagination failed: {limit:?}")),
    )
}

#[cfg(test)]
#[path = "helpers_tests.rs"]
mod tests;
