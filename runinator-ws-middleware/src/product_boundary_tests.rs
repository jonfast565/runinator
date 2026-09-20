use super::*;
use axum::{Router, middleware::from_fn_with_state, routing::get};
use runinator_models::licensing::LicenseStatus;
use tower::ServiceExt;

fn personal_router() -> Router {
    let policy = Arc::new(RuntimePolicy::new(
        OperatingProfile::Personal,
        LicenseStatus::personal(),
    ));
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .layer(from_fn_with_state(policy, product_boundary_middleware))
}

#[tokio::test]
async fn missing_peer_metadata_is_rejected_in_personal() {
    let response = personal_router()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn loopback_peer_is_allowed_in_personal() {
    let mut request = Request::get("/health").body(Body::empty()).unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))));
    let response = personal_router().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}
