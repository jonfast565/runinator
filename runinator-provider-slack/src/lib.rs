use std::sync::Arc;
use std::time::Duration;

mod errors;
mod read;

use runinator_models::json;
use runinator_models::providers::ActionAuthenticationAlternative;
use runinator_models::providers::ActionAuthenticationMetadata;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::CredentialInjection;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_models::types::RuninatorField;
use runinator_models::value::{Map, Value};
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};
use serde::Deserialize;

use crate::errors::{API_ERROR, HTTP_ERROR, INVALID_JSON, INVALID_PARAMS, UNSUPPORTED_ACTION};

fn send_message(request: ProviderExecutionRequest) -> Result<TaskExecutionResult, SendableError> {
    let params: SendMessageParams = parse_params(&request)?;
    let team_id = params.team_id.clone();
    let payload = build_send_message_payload(params)?;
    let client = build_client(request.timeout_secs)?;
    let builder = client
        .post("https://slack.com/api/chat.postMessage")
        .header("Accept", "application/json")
        .json(&payload);
    let response =
        runinator_provider_support::apply_blocking_http_credentials(builder, &request)?.send()?;
    let mut output = parse_slack_ok(response)?;
    add_interaction_receipt(&mut output, team_id.as_deref());
    Ok(TaskExecutionResult {
        message: Some("slack message sent".into()),
        output_json: Some(output),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

fn add_interaction_receipt(output: &mut Value, team_id: Option<&str>) {
    let Some(team_id) = team_id else {
        return;
    };
    let Some(object) = output.as_object_mut() else {
        return;
    };
    let channel = object.get("channel").cloned().unwrap_or(Value::Null);
    let correlation_key = object.get("ts").cloned().unwrap_or(Value::Null);
    object.insert(
        "interaction_receipt".into(),
        json!({
            "source": format!("slack:{team_id}"),
            "scope": channel,
            "correlation_key": correlation_key,
        }),
    );
}

// shared blocking client honoring the request timeout.
pub(crate) fn build_client(timeout_secs: i64) -> Result<reqwest::blocking::Client, SendableError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(1) as u64))
        .user_agent("runinator")
        .build()
        .map_err(|err| -> SendableError { Box::new(err) })
}

runinator_provider_support::provider_parse_params!(crate::errors::INVALID_PARAMS);

fn build_send_message_payload(params: SendMessageParams) -> Result<Value, SendableError> {
    let mut payload = Map::new();
    payload.insert("channel".into(), json!(params.channel));
    payload.insert("text".into(), json!(params.text));

    if let Some(attachments) = params.attachments {
        validate_attachments(&attachments)?;
        payload.insert("attachments".into(), attachments);
    }
    insert_array_param(&mut payload, "blocks", params.blocks)?;

    if let Some(thread_ts) = params.thread_ts {
        payload.insert("thread_ts".into(), json!(thread_ts));
    }
    if let Some(mrkdwn) = params.mrkdwn {
        payload.insert("mrkdwn".into(), json!(mrkdwn));
    }
    if let Some(unfurl_links) = params.unfurl_links {
        payload.insert("unfurl_links".into(), json!(unfurl_links));
    }
    if let Some(unfurl_media) = params.unfurl_media {
        payload.insert("unfurl_media".into(), json!(unfurl_media));
    }

    Ok(Value::Object(payload))
}

fn insert_array_param(
    payload: &mut Map,
    name: &str,
    value: Option<Value>,
) -> Result<(), SendableError> {
    let Some(value) = value else {
        return Ok(());
    };
    if !value.is_array() {
        return Err(INVALID_PARAMS.error(format!("{name} must be a JSON array")));
    }
    payload.insert(name.into(), value);
    Ok(())
}

// validates a Slack Web API response (HTTP status + the JSON `ok` field) and
// returns the parsed body. shared by the send and read paths.
pub(crate) fn parse_slack_ok(
    response: reqwest::blocking::Response,
) -> Result<Value, SendableError> {
    let status = response.status();
    let text = response.text()?;
    parse_slack_body(status, &text)
}

fn parse_slack_body(status: reqwest::StatusCode, text: &str) -> Result<Value, SendableError> {
    if !status.is_success() {
        return Err(HTTP_ERROR.error(format!("HTTP {status}: {text}")));
    }

    let output: Value = serde_json::from_str(text)
        .map_err(|err| INVALID_JSON.error(format!("Slack response was not JSON: {err}")))?;
    let ok = output.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if !ok {
        let message = output
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Slack API returned ok=false");
        return Err(API_ERROR.error(message));
    }
    Ok(output)
}

pub(crate) fn token_param() -> ParameterMetadata {
    ParameterMetadata::required("token", RuninatorType::String)
        .secret()
        .inject(CredentialInjection::Parameter {
            name: "token".into(),
            template: "${secret}".into(),
        })
        .inject(CredentialInjection::Header {
            name: "Authorization".into(),
            template: "Bearer ${secret}".into(),
        })
}

// type-checks the attachments array against SlackAttachment, accepting unknown
// fields. errors carry the serde message so the offending field is identifiable.
fn validate_attachments(value: &Value) -> Result<(), SendableError> {
    let bridged = serde_json::to_value(value)
        .map_err(|err| INVALID_PARAMS.error(format!("attachments: {err}")))?;
    serde_json::from_value::<Vec<SlackAttachment>>(bridged)
        .map_err(|err| INVALID_PARAMS.error(format!("attachments: {err}")))?;
    Ok(())
}

// metadata schema mirroring SlackAttachment; open (additional Any) so extra Slack
// fields remain valid while the known ones are typed for the REXRAP/command-center.
fn attachment_type() -> RuninatorType {
    RuninatorType::open_typed_structure(
        [
            ("fallback", RuninatorField::optional(RuninatorType::String)),
            ("color", RuninatorField::optional(RuninatorType::String)),
            ("pretext", RuninatorField::optional(RuninatorType::String)),
            (
                "author_name",
                RuninatorField::optional(RuninatorType::String),
            ),
            (
                "author_link",
                RuninatorField::optional(RuninatorType::String),
            ),
            (
                "author_icon",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("title", RuninatorField::optional(RuninatorType::String)),
            (
                "title_link",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("text", RuninatorField::optional(RuninatorType::String)),
            (
                "fields",
                RuninatorField::optional(RuninatorType::array(attachment_field_type())),
            ),
            ("image_url", RuninatorField::optional(RuninatorType::String)),
            ("thumb_url", RuninatorField::optional(RuninatorType::String)),
            ("footer", RuninatorField::optional(RuninatorType::String)),
            (
                "footer_icon",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("ts", RuninatorField::optional(RuninatorType::Integer)),
            (
                "mrkdwn_in",
                RuninatorField::optional(RuninatorType::array(RuninatorType::String)),
            ),
        ],
        RuninatorType::Any,
    )
}

fn attachment_field_type() -> RuninatorType {
    RuninatorType::open_typed_structure(
        [
            ("title", RuninatorField::optional(RuninatorType::String)),
            ("value", RuninatorField::optional(RuninatorType::String)),
            ("short", RuninatorField::optional(RuninatorType::Boolean)),
        ],
        RuninatorType::Any,
    )
}

fn slack_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("ok", RuninatorType::Boolean),
        ResultMetadata::new("channel", RuninatorType::String),
        ResultMetadata::new("ts", RuninatorType::String),
        ResultMetadata::new("message", RuninatorType::map(RuninatorType::Any)),
    ]
}

#[cfg(test)]
mod lib_tests;

mod send_message_params;
use send_message_params::SendMessageParams;

mod slack_attachment;
use slack_attachment::SlackAttachment;

mod attachment_field;
use attachment_field::AttachmentField;

mod slack_provider;
pub use slack_provider::SlackProvider;
