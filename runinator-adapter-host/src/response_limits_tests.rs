//! Event-limit precedence and inclusive serialized-output boundaries.
use super::*;

#[test]
fn event_limit_precedes_output_limit() {
    let limits = HostLimits {
        body_bytes: DEFAULT_BODY_LIMIT,
        output_bytes: 1,
        event_count: 16,
        timeout: DEFAULT_TIMEOUT,
    };
    let (status, Json(value)) = limited_event_response(&json!({"events": []}), 17, 16, limits);
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(value, json!({"error": "adapter emitted too many events"}));
}

#[test]
fn exact_limits_are_accepted_and_excess_output_is_rejected() {
    let response = json!({"events": []});
    let output_bytes = serde_json::to_vec(&response).unwrap().len();
    let limits = HostLimits {
        body_bytes: DEFAULT_BODY_LIMIT,
        output_bytes,
        event_count: 16,
        timeout: DEFAULT_TIMEOUT,
    };
    let (status, Json(value)) = limited_event_response(&response, 16, 16, limits);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value, response);
    let (status, Json(value)) = limited_event_response(
        &response,
        16,
        16,
        HostLimits {
            output_bytes: output_bytes - 1,
            ..limits
        },
    );
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(value, json!({"error": "adapter output exceeds limit"}));
}
