//! Credential writes may use platform ownership outside the distributed profile.

use super::*;
use axum::{Extension, body::Body, http::Request};
use runinator_models::{
    auth::AuthContext, licensing::LicenseStatus, operating_profile::OperatingProfile,
};
use runinator_ws_middleware::RuntimePolicy;
use tower::ServiceExt;

#[tokio::test]
async fn credential_write_requires_an_org_only_in_distributed() {
    for (profile, expected) in [
        (OperatingProfile::Personal, StatusCode::OK),
        (OperatingProfile::Team, StatusCode::OK),
        (OperatingProfile::Distributed, StatusCode::BAD_REQUEST),
    ] {
        let (db, path) = test_db().await;
        let db = Arc::new(db);
        let policy = Arc::new(RuntimePolicy::new(profile, LicenseStatus::personal()));
        let app = crate::handlers::credentials::routes(db.clone())
            .layer(Extension(policy))
            .layer(Extension(AuthContext::local_owner()));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/credentials")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"scope":"tests","name":"token","value":"secret","kind":"secret"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), expected, "profile {profile}");
        drop(db);
        let _ = std::fs::remove_file(path);
    }
}
