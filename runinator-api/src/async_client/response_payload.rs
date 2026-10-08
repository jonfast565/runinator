use runinator_models::{value::Value, workflows::WorkflowRun};

use crate::{ApiError, Result};

pub(super) fn workflow_run(body: &Value) -> Result<WorkflowRun> {
    let run = body
        .get("run")
        .cloned()
        .ok_or_else(|| ApiError::UnexpectedResponse("missing run".into()))?;
    serde_json::from_value(run.into()).map_err(|err| ApiError::UnexpectedResponse(err.to_string()))
}

pub(super) fn credential_secret(body: &Value) -> Result<String> {
    body.get("value")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| ApiError::UnexpectedResponse("missing credential secret".into()))
}

#[cfg(test)]
#[path = "response_payload_tests.rs"]
mod tests;
