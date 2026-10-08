//! Oversized requests retain operation-specific errors before child execution.
use super::*;

#[tokio::test]
async fn oversized_requests_are_rejected_before_loading_a_library() {
    let limits = HostLimits {
        body_bytes: 1,
        output_bytes: DEFAULT_OUTPUT_LIMIT,
        event_count: DEFAULT_EVENT_LIMIT,
        timeout: DEFAULT_TIMEOUT,
    };
    for (operation, expected) in [
        (DynamicOperation::Handle, "adapter request exceeds limit"),
        (DynamicOperation::Poll, "adapter poll request exceeds limit"),
        (
            DynamicOperation::Validate,
            "adapter validation request exceeds limit",
        ),
    ] {
        let response: Result<Value, String> = operation
            .invoke(Path::new("nonexistent-adapter-library"), &json!({}), limits)
            .await;
        assert_eq!(response.unwrap_err(), expected);
    }
}
