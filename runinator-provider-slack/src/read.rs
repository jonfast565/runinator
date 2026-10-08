// read-only Slack Web API actions (channels, history, threads, search). all are
// get calls that take a bearer token plus query parameters and return the raw
// slack json body. the action table drives both metadata and execution so the
// two cannot drift.

use runinator_models::runs::{ProviderExecutionRequest, TaskExecutionResult};
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;

use crate::errors::INVALID_PARAMS;
use crate::{build_client, parse_slack_ok};

const API_BASE: &str = "https://slack.com/api/";

pub(crate) use runinator_provider_metadata::slack::read::{
    ParamKind, ReadAction, ReadParam, find_action,
};

pub(crate) fn execute_read(
    action: &ReadAction,
    request: &ProviderExecutionRequest,
) -> Result<TaskExecutionResult, SendableError> {
    let params = &request.parameters;
    let token = params
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| INVALID_PARAMS.error("token is required"))?
        .to_string();

    let query = build_query(action, params)?;

    let mut url = reqwest::Url::parse(&format!("{API_BASE}{}", action.endpoint))
        .map_err(|err| INVALID_PARAMS.error(format!("bad Slack url: {err}")))?;
    url.query_pairs_mut().extend_pairs(query.iter());

    let client = build_client(request.timeout_secs)?;
    let response = client
        .get(url)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .send()?;
    let output = parse_slack_ok(response)?;

    Ok(TaskExecutionResult {
        message: Some(format!("slack {} ok", action.function)),
        output_json: Some(output),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

// renders the declared params present in the request into GET query pairs,
// enforcing required params and scalar typing.
pub(crate) fn build_query(
    action: &ReadAction,
    params: &Value,
) -> Result<Vec<(String, String)>, SendableError> {
    let mut query = Vec::new();
    for param in action.params {
        let value = params.get(param.name);
        let Some(value) = value.filter(|value| !value.is_null()) else {
            if param.required {
                return Err(INVALID_PARAMS.error(format!("{} is required", param.name)));
            }
            continue;
        };
        query.push((param.name.to_string(), scalarize(param, value)?));
    }
    Ok(query)
}

fn scalarize(param: &ReadParam, value: &Value) -> Result<String, SendableError> {
    match param.kind {
        ParamKind::Str => value
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| INVALID_PARAMS.error(format!("{} must be a string", param.name))),
        ParamKind::Int => value
            .as_i64()
            .map(|n| n.to_string())
            .or_else(|| value.as_str().map(str::to_string))
            .ok_or_else(|| INVALID_PARAMS.error(format!("{} must be an integer", param.name))),
        ParamKind::Bool => value
            .as_bool()
            .map(|b| b.to_string())
            .ok_or_else(|| INVALID_PARAMS.error(format!("{} must be a boolean", param.name))),
        ParamKind::StrList => {
            let items = value
                .as_array()
                .ok_or_else(|| INVALID_PARAMS.error(format!("{} must be an array", param.name)))?;
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                let part = item.as_str().ok_or_else(|| {
                    INVALID_PARAMS.error(format!("{} entries must be strings", param.name))
                })?;
                parts.push(part.to_string());
            }
            Ok(parts.join(","))
        }
    }
}
