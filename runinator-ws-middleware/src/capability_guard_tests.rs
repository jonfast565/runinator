use super::*;
use axum::{Router, middleware::from_fn_with_state, routing::get};
use chrono::{Duration, Utc};
use runinator_models::licensing::{
    LicenseClaims, LicenseLimits, LicenseState, LicenseStatus, LicenseTier,
};
use tower::ServiceExt;
use uuid::Uuid;

fn team_policy(state: LicenseState) -> Arc<RuntimePolicy> {
    let expires_at = if state == LicenseState::Restricted {
        Utc::now() - Duration::days(15)
    } else {
        Utc::now() + Duration::days(1)
    };
    Arc::new(RuntimePolicy::new(
        runinator_models::operating_profile::OperatingProfile::Team,
        LicenseStatus {
            state,
            claims: Some(LicenseClaims {
                schema_version: 1,
                license_id: Uuid::new_v4(),
                customer: "test".into(),
                installation_id: Uuid::new_v4(),
                tier: LicenseTier::Team,
                limits: LicenseLimits::default(),
                iat: Utc::now().timestamp(),
                nbf: Utc::now().timestamp(),
                exp: expires_at.timestamp(),
            }),
            expires_at: Some(expires_at),
            grace_ends_at: Some(expires_at + Duration::days(14)),
        },
    ))
}

fn guarded_router(policy: Arc<RuntimePolicy>) -> Router {
    Router::new()
        .route("/resource", get(|| async { "ok" }).post(|| async { "ok" }))
        .route_layer(from_fn_with_state(
            CapabilityGuardState {
                policy,
                capability: RuntimeCapability::Organizations,
            },
            capability_guard_middleware,
        ))
}

#[tokio::test]
async fn unavailable_capability_is_hidden() {
    let policy = Arc::new(RuntimePolicy::new(
        runinator_models::operating_profile::OperatingProfile::Personal,
        LicenseStatus::personal(),
    ));
    let response = guarded_router(policy)
        .oneshot(Request::get("/resource").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn valid_license_allows_capability_route() {
    let response = guarded_router(team_policy(LicenseState::Valid))
        .oneshot(Request::get("/resource").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn restricted_license_keeps_reads_but_blocks_mutations() {
    let policy = team_policy(LicenseState::Restricted);
    let read = guarded_router(policy.clone())
        .oneshot(Request::get("/resource").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let write = guarded_router(policy)
        .oneshot(Request::post("/resource").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(read.status(), StatusCode::OK);
    assert_eq!(write.status(), StatusCode::PAYMENT_REQUIRED);
}
