//! HTTP event and serialized-output limits shared by webhook and poll responses.
use super::*;

pub(super) fn limited_event_response(
    response: &impl serde::Serialize,
    event_count: usize,
    event_limit: usize,
    limits: HostLimits,
) -> (StatusCode, Json<Value>) {
    if event_count > event_limit {
        return (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": "adapter emitted too many events" })),
        );
    }
    let value = serde_json::to_value(response).unwrap_or_default();
    if serde_json::to_vec(&value).is_ok_and(|bytes| bytes.len() > limits.output_bytes) {
        return (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": "adapter output exceeds limit" })),
        );
    }
    (StatusCode::OK, Json(value))
}

#[cfg(test)]
#[path = "response_limits_tests.rs"]
mod tests;
