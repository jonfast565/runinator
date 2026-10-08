use std::sync::Arc;
use std::time::Duration;

use runinator_jira::{JiraClient, JiraCredentials, JiraOperation};
use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::comments::{comment_payload, jira_fetch_comments};
use crate::error::{UNSUPPORTED_ACTION, client_error};
use crate::params::{
    JiraCommentParams, JiraCommentsParams, JiraIssueKeyParams, JiraSearchParams,
    JiraTransitionParams, parse_params,
};
use crate::reconciliation::{ensure_comment, ensure_transition};
use crate::response::json_response;
use crate::search::jira_search_all;

#[derive(Clone)]
pub struct JiraProvider;

impl Provider for JiraProvider {
    fn name(&self) -> String {
        "jira".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::jira::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let base_url = request
            .parameters
            .get("base_url")
            .and_then(runinator_models::value::Value::as_str)
            .unwrap_or_default();
        let token = request
            .parameters
            .get("token")
            .and_then(runinator_models::value::Value::as_str)
            .unwrap_or_default();
        let email = request
            .parameters
            .get("email")
            .and_then(runinator_models::value::Value::as_str)
            .unwrap_or_default();
        let client = JiraClient::new(
            base_url,
            JiraCredentials {
                email: email.into(),
                token: token.into(),
            },
            Duration::from_secs(request.timeout_secs.max(1) as u64),
        )
        .map_err(|error| client_error("jira client build failed", error))?;
        let function = request.action_function.as_str();
        let response = match function {
            "search_external_items" | "search" => {
                let p: JiraSearchParams = parse_params(&request)?;
                return jira_search_all(&client, &p);
            }
            "fetch_item" | "fetch" => {
                let p: JiraIssueKeyParams = parse_params(&request)?;
                jira_call(
                    &client,
                    JiraOperation::Issue {
                        key: p.key,
                        fields: None,
                    },
                    "jira fetch request failed",
                )?
            }
            "add_comment" | "comment" => {
                let p: JiraCommentParams = parse_params(&request)?;
                jira_call(
                    &client,
                    JiraOperation::AddComment {
                        key: p.key,
                        body: comment_payload(&p.body),
                    },
                    "jira comment request failed",
                )?
            }
            "ensure_comment" => return ensure_comment(&client, &request),
            "read_comments" | "comments" => {
                let p: JiraCommentsParams = parse_params(&request)?;
                return jira_fetch_comments(&client, &p, &request.artifact_dir);
            }
            "transition_item" | "transition" => {
                let p: JiraTransitionParams = parse_params(&request)?;
                jira_call(
                    &client,
                    JiraOperation::Transition {
                        key: p.key,
                        transition_id: p.transition_id,
                        update: None,
                    },
                    "jira transition request failed",
                )?
            }
            "ensure_transition" => return ensure_transition(&client, &request),
            "poll_status" | "poll" => {
                let p: JiraIssueKeyParams = parse_params(&request)?;
                jira_call(
                    &client,
                    JiraOperation::Issue {
                        key: p.key,
                        fields: None,
                    },
                    "jira poll request failed",
                )?
            }
            other => {
                return Err(UNSUPPORTED_ACTION.error(other));
            }
        };
        json_response(response)
    }
}

pub(crate) fn jira_call(
    client: &JiraClient,
    operation: JiraOperation,
    context: &str,
) -> Result<serde_json::Value, SendableError> {
    client
        .execute(operation)
        .map_err(|error| client_error(context, error))
}
