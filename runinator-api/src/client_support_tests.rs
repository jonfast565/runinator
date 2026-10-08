//! Shared client URL and credential compatibility.
use super::*;

#[test]
fn service_paths_preserve_relative_join_and_query_semantics() {
    for (base, path, expected) in [
        (
            "http://localhost/api/",
            "///runs?limit=2",
            "http://localhost/api/runs?limit=2",
        ),
        ("http://localhost/api", "/runs", "http://localhost/runs"),
        ("http://localhost/api/", "/", "http://localhost/api/"),
        (
            "http://localhost/api/",
            "/https://other.test/runs",
            "https://other.test/runs",
        ),
    ] {
        assert_eq!(join_service_url(base, path).unwrap().as_str(), expected);
    }
}

#[test]
fn invalid_urls_retain_error_context() {
    assert!(matches!(
        join_service_url("invalid", "/runs"),
        Err(ApiError::InvalidBaseUrl { url, .. }) if url == "invalid"
    ));
    assert!(matches!(
        join_service_url("mailto:user@example.com", "///runs"),
        Err(ApiError::InvalidPath { base, path, .. })
            if base.as_str() == "mailto:user@example.com" && path == "runs"
    ));
}

#[test]
fn credentials_ignore_empty_or_invalid_tokens_and_preserve_valid_whitespace() {
    for token in [None, Some(""), Some("invalid\r\ntoken")] {
        assert!(bearer_headers(token).is_none());
    }
    for token in ["token", " token ", " "] {
        let headers = bearer_headers(Some(token)).unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[AUTHORIZATION], format!("Bearer {token}"));
    }
}
