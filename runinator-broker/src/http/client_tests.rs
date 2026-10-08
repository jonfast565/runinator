//! HTTP status and response-body compatibility.

use super::*;

#[test]
fn publish_status_preserves_success_and_channel_specific_conflicts() {
    for status in [StatusCode::OK, StatusCode::CREATED] {
        assert!(publish_status(status, "wake publish", Some("key".into())).is_ok());
        assert!(publish_status(status, "control publish", None).is_ok());
    }
    assert!(matches!(
        publish_status(StatusCode::CONFLICT, "wake publish", Some("key".into())),
        Err(BrokerError::Duplicate(key)) if key == "key"
    ));
    for (status, operation, key) in [
        (StatusCode::CONFLICT, "control publish", None),
        (
            StatusCode::UNAUTHORIZED,
            "ingress publish",
            Some("key".into()),
        ),
        (StatusCode::NO_CONTENT, "effect publish", None),
    ] {
        assert!(matches!(
            publish_status(status, operation, key),
            Err(BrokerError::Internal(message))
                if message == format!("unexpected {operation} status: {status}")
        ));
    }
}

fn response(status: StatusCode, body: &'static str) -> Response {
    axum::http::Response::builder()
        .status(status)
        .body(reqwest::Body::from(body))
        .unwrap()
        .into()
}

#[tokio::test]
async fn receive_rejects_status_before_attempting_to_decode_the_body() {
    for status in [
        StatusCode::CREATED,
        StatusCode::UNAUTHORIZED,
        StatusCode::CONFLICT,
    ] {
        let result = decode_receive::<serde_json::Value>(
            response(status, "invalid json"),
            "control receive",
        )
        .await;
        assert!(matches!(
            result,
            Err(BrokerError::Internal(message))
                if message == format!("unexpected control receive status: {status}")
        ));
    }
}

#[tokio::test]
async fn receive_decodes_only_ok_responses_and_preserves_decode_errors() {
    let payload = decode_receive::<serde_json::Value>(
        response(StatusCode::OK, r#"{"delivery":{"delivery_id":"test"}}"#),
        "agent receive",
    )
    .await
    .unwrap();
    assert_eq!(payload["delivery"]["delivery_id"], "test");

    let result = decode_receive::<serde_json::Value>(
        response(StatusCode::OK, "invalid json"),
        "agent receive",
    )
    .await;
    assert!(matches!(result, Err(BrokerError::Internal(_))));
}
