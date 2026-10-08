//! credential extraction and transport precedence.

use axum::{
    body::Body,
    http::{Request, header::SEC_WEBSOCKET_PROTOCOL},
};

use super::extract_credential;

#[test]
fn extracts_a_websocket_bearer_token_from_the_auth_subprotocol_pair() {
    let request = Request::builder()
        .uri("/ws/events")
        .header(
            SEC_WEBSOCKET_PROTOCOL,
            "runinator-auth, runinator-token.header.payload.signature",
        )
        .body(Body::empty())
        .expect("request");

    assert_eq!(
        extract_credential(&request).as_deref(),
        Some("header.payload.signature")
    );
}

#[test]
fn rejects_websocket_query_tokens() {
    let request = Request::builder()
        .uri("/ws/events?token=unsupported")
        .body(Body::empty())
        .expect("request");

    assert_eq!(extract_credential(&request), None);
}

#[test]
fn http_credentials_take_precedence_over_websocket_credentials() {
    let request = Request::builder()
        .header("authorization", "Bearer  http-token ")
        .header("x-api-key", " api-key ")
        .header(
            SEC_WEBSOCKET_PROTOCOL,
            "runinator-auth, runinator-token.ws-token",
        )
        .body(Body::empty())
        .unwrap();
    assert_eq!(extract_credential(&request).as_deref(), Some("http-token"));

    let mut request = request;
    request
        .headers_mut()
        .insert("authorization", "Basic ignored".parse().unwrap());
    assert_eq!(extract_credential(&request).as_deref(), Some("api-key"));
    request.headers_mut().remove("x-api-key");
    assert_eq!(extract_credential(&request).as_deref(), Some("ws-token"));
}

#[test]
fn websocket_auth_requires_an_adjacent_nonempty_token() {
    for protocols in [
        "runinator-token.orphan",
        "runinator-auth",
        "runinator-auth, runinator-token.",
        "runinator-auth, unrelated, runinator-token.later",
        "runinator-auth, unrelated, runinator-auth, runinator-token.later",
    ] {
        let request = Request::builder()
            .header(SEC_WEBSOCKET_PROTOCOL, protocols)
            .body(Body::empty())
            .unwrap();
        assert_eq!(extract_credential(&request), None, "{protocols}");
    }
}
