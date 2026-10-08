//! profile transport status mapping and administrator enforcement.
use super::*;
use axum::response::IntoResponse;
use runinator_engine::services::{OperatingProfileOperations, ProfileTransitionCoordinator};
use runinator_models::{
    licensing::LicenseStatus,
    operating_profile::{OperatingProfile, ProfileTransitionRequest},
};
use runinator_ws_middleware::RuntimePolicy;
use runinator_ws_runtime::{handlers::system, profile_policy_adapter::ProfilePolicyAdapter};

#[tokio::test]
async fn profile_handlers_preserve_authorization_and_transition_statuses() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let policy = Arc::new(RuntimePolicy::new(
        OperatingProfile::Personal,
        LicenseStatus::missing(),
    ));
    let coordinator = Arc::new(ProfileTransitionCoordinator::new(
        Arc::new(OperatingProfileOperations::new(db)),
        Arc::new(ProfilePolicyAdapter(policy.clone())),
    ));
    let request = |target| ProfileTransitionRequest {
        target,
        admin_username: None,
        admin_password: None,
    };
    let mut non_admin = AuthContext::local_owner();
    non_admin.platform_role = None;
    let denied = system::transition_profile(
        Extension(coordinator.clone()),
        Extension(policy.clone()),
        Extension(non_admin),
        ValidatedJson(request(OperatingProfile::Team)),
    )
    .await
    .into_response();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let unlicensed = system::transition_profile(
        Extension(coordinator.clone()),
        Extension(policy.clone()),
        Extension(AuthContext::local_owner()),
        ValidatedJson(request(OperatingProfile::Team)),
    )
    .await
    .into_response();
    assert_eq!(unlicensed.status(), StatusCode::PAYMENT_REQUIRED);
    let distributed = system::transition_profile(
        Extension(coordinator.clone()),
        Extension(policy.clone()),
        Extension(AuthContext::local_owner()),
        ValidatedJson(request(OperatingProfile::Distributed)),
    )
    .await
    .into_response();
    assert_eq!(distributed.status(), StatusCode::CONFLICT);
    let missing = system::cancel_transition(
        Extension(coordinator.clone()),
        Extension(AuthContext::local_owner()),
    )
    .await
    .into_response();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    policy.set_profile(OperatingProfile::Team);
    let accepted = system::transition_profile(
        Extension(coordinator.clone()),
        Extension(policy.clone()),
        Extension(AuthContext::local_owner()),
        ValidatedJson(request(OperatingProfile::Personal)),
    )
    .await
    .into_response();
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert!(policy.snapshot().admissions_paused);
    let cancelled = system::cancel_transition(
        Extension(coordinator),
        Extension(AuthContext::local_owner()),
    )
    .await
    .into_response();
    assert_eq!(cancelled.status(), StatusCode::OK);
    assert!(!policy.snapshot().admissions_paused);
    let _ = std::fs::remove_file(path);
}
