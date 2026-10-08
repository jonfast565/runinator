use std::{fs, path::Path};

use axum::{Router, body::Body, http::Request, routing::post};
use runinator_models::auth::LoginRequest;
use tower::ServiceExt;

use super::*;

async fn login(ValidatedJson(_): ValidatedJson<LoginRequest>) -> StatusCode {
    StatusCode::NO_CONTENT
}

#[tokio::test]
async fn rejects_semantically_invalid_json_before_the_handler() {
    let app = Router::new().route("/", post(login));
    let response = app
        .oneshot(
            Request::post("/")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"username":" ","password":"secret"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn handler_crates_do_not_accept_unvalidated_json_bodies() {
    fn inspect(path: &Path, violations: &mut Vec<String>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                inspect(&path, violations);
            } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                let source = fs::read_to_string(&path).unwrap();
                for (line_number, line) in source.lines().enumerate() {
                    if line.contains(": Json<") {
                        violations.push(format!(
                            "{}:{} uses raw Json request extraction",
                            path.display(),
                            line_number + 1
                        ));
                    }
                }
            }
        }
    }

    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut violations = Vec::new();
    for crate_name in [
        "runinator-ws-identity",
        "runinator-ws-authoring",
        "runinator-ws-runtime",
    ] {
        inspect(
            &workspace.join(crate_name).join("src").join("handlers"),
            &mut violations,
        );
    }
    assert!(
        violations.is_empty(),
        "all JSON request bodies must use ValidatedJson:\n{}",
        violations.join("\n")
    );
}

async fn optional_login(body: Option<ValidatedJson<LoginRequest>>) -> StatusCode {
    if body.is_none() {
        return StatusCode::ACCEPTED;
    }
    StatusCode::NO_CONTENT
}

#[tokio::test]
async fn required_and_optional_bodies_share_validation_and_error_envelopes() {
    let app = Router::new()
        .route("/required", post(login))
        .route("/optional", post(optional_login));
    let oversized_key = "x".repeat(257);
    let dynamic_error = serde_json::json!({oversized_key: null}).to_string();
    for (body, expected_status, expected_path) in [
        (
            r#"{"username":"admin","password":"secret"}"#,
            StatusCode::NO_CONTENT,
            None,
        ),
        (
            r#"{"username":" ","password":"secret"}"#,
            StatusCode::BAD_REQUEST,
            Some("username"),
        ),
        (
            r#"{"username":42,"password":"secret"}"#,
            StatusCode::BAD_REQUEST,
            None,
        ),
        ("{", StatusCode::BAD_REQUEST, None),
        (
            dynamic_error.as_str(),
            StatusCode::BAD_REQUEST,
            Some("payload"),
        ),
    ] {
        let mut replies = Vec::new();
        for path in ["/required", "/optional"] {
            let response = app
                .clone()
                .oneshot(
                    Request::post(path)
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_owned()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected_status);
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            if expected_status == StatusCode::BAD_REQUEST {
                let error: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(error["path"].as_str(), expected_path);
                assert!(error["message"].is_string());
                assert!(error.get("expected").is_none());
                assert!(error.get("actual").is_none());
            }
            replies.push(bytes);
        }
        assert_eq!(replies[0], replies[1]);
    }
    let response = app
        .oneshot(Request::post("/optional").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
}
