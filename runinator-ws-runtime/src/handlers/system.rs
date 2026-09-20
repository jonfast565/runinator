use std::{sync::Arc, time::Duration};

use axum::{Extension, Json, http::StatusCode, response::IntoResponse};
use chrono::Utc;
use runinator_engine::services::OperatingProfileOperations;
use runinator_license::{LicenseVerifier, tier_authorizes};
use runinator_models::{
    auth::AuthContext,
    licensing::LicenseState,
    operating_profile::{
        OperatingProfile, ProfileTransition, ProfileTransitionRequest, ProfileTransitionState,
    },
};
use runinator_store::DatabaseImpl;
use runinator_ws_core::openapi::docs::{EndpointDoc, Example, endpoint};
use runinator_ws_middleware::RuntimePolicy;
use uuid::Uuid;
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
    Json(request): Json<LicenseInstallRequest>,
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

pub async fn transition_profile<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
    Json(request): Json<ProfileTransitionRequest>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    let source = policy.profile();
    if source == request.target {
        return (StatusCode::OK, Json(policy.system_profile())).into_response();
    }
    if source == OperatingProfile::Distributed || request.target == OperatingProfile::Distributed {
        return (
            StatusCode::CONFLICT,
            "distributed is a deployment topology and cannot be entered or left at runtime",
        )
            .into_response();
    }
    if policy
        .snapshot()
        .transition
        .is_some_and(|transition| transition.state == ProfileTransitionState::Draining)
    {
        return (
            StatusCode::CONFLICT,
            "a profile transition is already running",
        )
            .into_response();
    }
    if request.target == OperatingProfile::Team {
        return enter_team(db, policy, request).await;
    }
    begin_personal_drain(db, policy).await
}

async fn enter_team<T: DatabaseImpl>(
    db: Arc<T>,
    policy: Arc<RuntimePolicy>,
    request: ProfileTransitionRequest,
) -> axum::response::Response {
    let snapshot = policy.snapshot();
    if !matches!(
        snapshot.license.state,
        LicenseState::Valid | LicenseState::Grace
    ) {
        return (
            StatusCode::PAYMENT_REQUIRED,
            "a valid Team license is required",
        )
            .into_response();
    }
    let Some(claims) = snapshot.license.claims else {
        return (
            StatusCode::PAYMENT_REQUIRED,
            "license claims are unavailable",
        )
            .into_response();
    };
    if !tier_authorizes(claims.tier, runinator_models::licensing::LicenseTier::Team) {
        return (
            StatusCode::PAYMENT_REQUIRED,
            "license does not authorize Team",
        )
            .into_response();
    }
    let operations = OperatingProfileOperations::new(db.clone());
    let user_count = match operations.user_count().await {
        Ok(count) => count,
        Err(error) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
        }
    };
    if user_count == 0 {
        let (Some(username), Some(password)) = (request.admin_username, request.admin_password)
        else {
            return (
                StatusCode::BAD_REQUEST,
                "admin_username and admin_password are required for the first Team activation",
            )
                .into_response();
        };
        let hash =
            match tokio::task::spawn_blocking(move || runinator_auth::hash_password(&password))
                .await
            {
                Ok(Ok(hash)) => hash,
                Ok(Err(error)) => return (StatusCode::BAD_REQUEST, error).into_response(),
                Err(error) => {
                    return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
                }
            };
        if let Err(error) = operations.create_platform_admin(username, hash).await {
            return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
        }
    }
    if let Err(error) = operations.persist_profile(OperatingProfile::Team).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_profile(OperatingProfile::Team);
    (StatusCode::OK, Json(policy.system_profile())).into_response()
}

async fn begin_personal_drain<T: DatabaseImpl>(
    db: Arc<T>,
    policy: Arc<RuntimePolicy>,
) -> axum::response::Response {
    let transition = ProfileTransition {
        id: Uuid::now_v7(),
        source: OperatingProfile::Team,
        target: OperatingProfile::Personal,
        state: ProfileTransitionState::Draining,
        started_at: Utc::now(),
        blocker_count: 0,
        message: Some("waiting for active workflow runs to finish".into()),
    };
    policy.set_admissions_paused(true);
    policy.set_transition(Some(transition.clone()));
    let transition_id = transition.id;
    let accepted = transition.clone();
    tokio::spawn(async move {
        let operations = OperatingProfileOperations::new(db);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30 * 60);
        loop {
            let current = policy.snapshot().transition;
            if !current.is_some_and(|value| {
                value.id == transition_id && value.state == ProfileTransitionState::Draining
            }) {
                return;
            }
            let active = match operations.active_run_count().await {
                Ok(count) => count,
                Err(error) => {
                    finish_failed(&policy, transition, error.to_string());
                    return;
                }
            };
            if active == 0 {
                if let Err(error) = operations.persist_profile(OperatingProfile::Personal).await {
                    finish_failed(&policy, transition, error.to_string());
                    return;
                }
                let _ = operations.revoke_all_sessions().await;
                policy.set_profile(OperatingProfile::Personal);
                policy.set_admissions_paused(false);
                let mut completed = transition;
                completed.state = ProfileTransitionState::Succeeded;
                completed.blocker_count = 0;
                completed.message = Some(
                    "personal profile is active; collaborative data is retained but dormant".into(),
                );
                policy.set_transition(Some(completed));
                return;
            }
            let mut progress = transition.clone();
            progress.blocker_count = active;
            policy.set_transition(Some(progress));
            if tokio::time::Instant::now() >= deadline {
                finish_failed(
                    &policy,
                    transition,
                    format!("timed out waiting for {active} active workflow runs"),
                );
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    (StatusCode::ACCEPTED, Json(accepted)).into_response()
}

fn finish_failed(policy: &RuntimePolicy, mut transition: ProfileTransition, message: String) {
    transition.state = ProfileTransitionState::Failed;
    transition.message = Some(message);
    policy.set_admissions_paused(false);
    policy.set_transition(Some(transition));
}

pub async fn cancel_transition(
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    let Some(mut transition) = policy.snapshot().transition else {
        return (StatusCode::NOT_FOUND, "no profile transition is active").into_response();
    };
    if transition.state != ProfileTransitionState::Draining {
        return (
            StatusCode::CONFLICT,
            "the profile transition is not cancellable",
        )
            .into_response();
    }
    transition.state = ProfileTransitionState::Cancelled;
    transition.message = Some("cancelled by an operator".into());
    policy.set_admissions_paused(false);
    policy.set_transition(Some(transition.clone()));
    (StatusCode::OK, Json(transition)).into_response()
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
            post(transition_profile::<T>).delete(cancel_transition),
        )
        .layer(Extension(verifier))
        .layer(Extension(db))
}

pub const DOCS: &[EndpointDoc] = &[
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
