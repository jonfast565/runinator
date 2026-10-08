use super::*;

#[test]
fn custom_http_methods_are_bounded() {
    let custom = axum::http::Method::from_bytes(b"CUSTOM").unwrap();
    assert_eq!(method(&custom), "OTHER");
}

#[test]
fn rejection_reasons_are_closed() {
    let response = axum::response::Response::builder()
        .status(axum::http::StatusCode::TOO_MANY_REQUESTS)
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(rejection_reason(&response), Some("rate_limited"));
    let response = axum::response::Response::builder()
        .status(axum::http::StatusCode::NOT_FOUND)
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(rejection_reason(&response), None);
}
