use runinator_jira::{JiraClient, JiraOperation, render_comment_body};
use runinator_models::json;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;

use crate::comments::{comment_payload, fetch_all_comments};
use crate::error::MISSING_OPERATION_KEY;
use crate::params::{JiraEnsureCommentParams, JiraEnsureTransitionParams, parse_params};
use crate::provider::jira_call;

fn operation_key(
    explicit: Option<String>,
    fallback: &Option<String>,
) -> Result<String, SendableError> {
    explicit
        .or_else(|| fallback.clone())
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| MISSING_OPERATION_KEY.bare())
}

pub(crate) fn ensure_comment(
    client: &JiraClient,
    request: &ProviderExecutionRequest,
) -> Result<TaskExecutionResult, SendableError> {
    let p: JiraEnsureCommentParams = parse_params(request)?;
    let operation_key = operation_key(p.operation_key, &request.idempotency_key)?;
    let marker = format!("[runinator-operation:{operation_key}]");
    let comments = fetch_all_comments(client, &p.key)?;
    if let Some(comment) = comments
        .iter()
        .find(|comment| render_comment_body(comment.get("body")).contains(&marker))
    {
        return Ok(TaskExecutionResult {
            message: Some("jira comment already existed".into()),
            output_json: Some(json!({
                "created": false,
                "operation_key": operation_key,
                "comment": comment
            })),
            chunks: Vec::new(),
            artifacts: Vec::new(),
        });
    }
    let comment = jira_call(
        client,
        JiraOperation::AddComment {
            key: p.key,
            body: comment_payload(&format!("{}\n\n{}", p.body, marker)),
        },
        "jira ensure comment request failed",
    )?;
    Ok(TaskExecutionResult {
        message: Some("jira comment created".into()),
        output_json: Some(json!({
            "created": true,
            "operation_key": operation_key,
            "comment": comment
        })),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

pub(crate) fn ensure_transition(
    client: &JiraClient,
    request: &ProviderExecutionRequest,
) -> Result<TaskExecutionResult, SendableError> {
    let p: JiraEnsureTransitionParams = parse_params(request)?;
    let operation_key = operation_key(p.operation_key, &request.idempotency_key)?;
    let issue = jira_call(
        client,
        JiraOperation::Issue {
            key: p.key.clone(),
            fields: Some("status".into()),
        },
        "jira status reconciliation failed",
    )?;
    let status = issue.pointer("/fields/status").cloned().unwrap_or_default();
    let reached_target = status
        .get("id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value == p.target_status)
        || status
            .get("name")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| value == p.target_status);
    if reached_target {
        return Ok(TaskExecutionResult {
            message: Some("jira issue already reached target status".into()),
            output_json: Some(json!({
                "changed": false,
                "operation_key": operation_key,
                "status": status,
                "response": issue
            })),
            chunks: Vec::new(),
            artifacts: Vec::new(),
        });
    }
    let transition = jira_call(
        client,
        JiraOperation::Transition {
            key: p.key,
            transition_id: p.transition_id,
            update: Some(
                json!({ "comment": [{ "add": comment_payload(&format!("[runinator-operation:{operation_key}]")) }] }).into(),
            ),
        },
        "jira ensure transition request failed",
    )?;
    Ok(TaskExecutionResult {
        message: Some("jira issue transitioned".into()),
        output_json: Some(json!({
            "changed": true,
            "operation_key": operation_key,
            "status": status,
            "response": transition
        })),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

#[cfg(test)]
#[path = "reconciliation_tests.rs"]
mod tests;
