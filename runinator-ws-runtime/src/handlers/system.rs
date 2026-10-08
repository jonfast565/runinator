use std::sync::Arc;

use axum::{Extension, Json, extract::Query, http::StatusCode, response::IntoResponse};
use chrono::Utc;
use runinator_engine::services::{
    ProfileTransitionCoordinator, ProfileTransitionError, ProfileTransitionOutcome,
};
use runinator_license::{LicenseVerifier, tier_authorizes};
use runinator_models::{
    auth::AuthContext,
    operating_profile::{ProfileTransitionPreflightRequest, ProfileTransitionRequest},
};
use runinator_store::DatabaseImpl;
use runinator_ws_core::openapi::docs::{EndpointDoc, Example, endpoint};
use runinator_ws_core::validation::ValidatedJson;
use runinator_ws_middleware::RuntimePolicy;
mod license_install_request;
use license_install_request::LicenseInstallRequest;
mod license_installation_response;
use license_installation_response::LicenseInstallationResponse;

pub async fn license_installation<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
    Extension(ctx): Extension<AuthContext>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    match runinator_engine::settings::load_or_create_license_installation_id(db.as_ref()).await {
        Ok(installation_id) => (
            StatusCode::OK,
            Json(LicenseInstallationResponse { installation_id }),
        )
            .into_response(),
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}

pub async fn license_status(
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    (StatusCode::OK, Json(policy.snapshot().license)).into_response()
}

pub async fn install_license<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(verifier): Extension<Arc<LicenseVerifier>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(request): ValidatedJson<LicenseInstallRequest>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    let installation_id =
        match runinator_engine::settings::load_or_create_license_installation_id(db.as_ref()).await
        {
            Ok(value) => value,
            Err(error) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
            }
        };
    let status = match verifier.verify(&request.token, installation_id, Utc::now()) {
        Ok(status) => status,
        Err(error) => return (StatusCode::BAD_REQUEST, error).into_response(),
    };
    if let Some(required) = policy.profile().required_license_tier()
        && !status
            .claims
            .as_ref()
            .is_some_and(|claims| tier_authorizes(claims.tier, required))
    {
        return (
            StatusCode::BAD_REQUEST,
            format!("license tier does not authorize {}", policy.profile()),
        )
            .into_response();
    }
    if let Err(error) =
        runinator_engine::settings::save_license_token(db.as_ref(), &request.token).await
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_license(status.clone());
    (StatusCode::OK, Json(status)).into_response()
}

pub async fn transition_profile(
    Extension(coordinator): Extension<Arc<ProfileTransitionCoordinator>>,
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(request): ValidatedJson<ProfileTransitionRequest>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    match coordinator.start(request).await {
        Ok(ProfileTransitionOutcome::Active(_)) => {
            (StatusCode::OK, Json(policy.system_profile())).into_response()
        }
        Ok(ProfileTransitionOutcome::Draining(transition)) => {
            (StatusCode::ACCEPTED, Json(transition)).into_response()
        }
        Err(error) => transition_error(error),
    }
}

pub async fn transition_preflight(
    Extension(coordinator): Extension<Arc<ProfileTransitionCoordinator>>,
    Extension(ctx): Extension<AuthContext>,
    Query(request): Query<ProfileTransitionPreflightRequest>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    match coordinator.preflight(request.target).await {
        Ok(preflight) => (StatusCode::OK, Json(preflight)).into_response(),
        Err(error) => transition_error(error),
    }
}

pub async fn cancel_transition(
    Extension(coordinator): Extension<Arc<ProfileTransitionCoordinator>>,
    Extension(ctx): Extension<AuthContext>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    match coordinator.cancel().await {
        Ok(transition) => (StatusCode::OK, Json(transition)).into_response(),
        Err(error) => transition_error(error),
    }
}

fn transition_error(error: ProfileTransitionError) -> axum::response::Response {
    let status = match error {
        ProfileTransitionError::Conflict(_) => StatusCode::CONFLICT,
        ProfileTransitionError::License(_) => StatusCode::PAYMENT_REQUIRED,
        ProfileTransitionError::Invalid(_) => StatusCode::BAD_REQUEST,
        ProfileTransitionError::NotFound => StatusCode::NOT_FOUND,
        ProfileTransitionError::Storage(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, error.message()).into_response()
}

pub fn routes<T: DatabaseImpl>(db: Arc<T>, verifier: Arc<LicenseVerifier>) -> axum::Router {
    use axum::routing::{get, post};
    axum::Router::new()
        .route(
            runinator_models::api_routes::API_SYSTEM_LICENSE,
            get(license_status).put(install_license::<T>),
        )
        .route(
            runinator_models::api_routes::API_SYSTEM_LICENSE_INSTALLATION,
            get(license_installation::<T>),
        )
        .route(
            runinator_models::api_routes::API_SYSTEM_PROFILE_TRANSITIONS,
            post(transition_profile).delete(cancel_transition),
        )
        .route(
            runinator_models::api_routes::API_SYSTEM_PROFILE_TRANSITION_PREFLIGHT,
            get(transition_preflight),
        )
        .layer(Extension(verifier))
        .layer(Extension(db))
}

pub const DOCS: &[EndpointDoc] = &[
    endpoint!(
        "get",
        "/system/profile/transitions/preflight",
        "Meta",
        "Preview an operating-profile change",
        "Reports active work and collaborative resources affected by a profile change.",
        false,
        None,
        &[],
        200,
        "transition preflight",
        Example::None
    ),
    endpoint!(
        "get",
        "/system/license",
        "Meta",
        "Read license status",
        "Returns redacted license state and claims.",
        false,
        None,
        &[],
        200,
        "license status",
        Example::None
    ),
    endpoint!(
        "put",
        "/system/license",
        "Meta",
        "Install a license",
        "Verifies and installs an installation-bound signed license.",
        false,
        None,
        &[],
        200,
        "license installed",
        Example::None
    ),
    endpoint!(
        "get",
        "/system/license/installation",
        "Meta",
        "Read installation identity",
        "Returns the stable installation id used when issuing a license.",
        false,
        None,
        &[],
        200,
        "installation identity",
        Example::None
    ),
    endpoint!(
        "post",
        "/system/profile/transitions",
        "Meta",
        "Change operating profile",
        "Switches between Personal and Team; Team to Personal drains active work first.",
        false,
        None,
        &[],
        202,
        "transition accepted",
        Example::None
    ),
    endpoint!(
        "delete",
        "/system/profile/transitions",
        "Meta",
        "Cancel profile transition",
        "Cancels an active drain and resumes admissions.",
        false,
        None,
        &[],
        200,
        "transition cancelled",
        Example::None
    ),
];
