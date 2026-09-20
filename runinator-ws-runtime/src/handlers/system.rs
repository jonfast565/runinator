use std::{sync::Arc, time::Duration};

use axum::{Extension, Json, extract::Query, http::StatusCode, response::IntoResponse};
use chrono::Utc;
use runinator_engine::services::OperatingProfileOperations;
use runinator_license::{LicenseVerifier, tier_authorizes};
use runinator_models::{
    auth::AuthContext,
    licensing::LicenseState,
    operating_profile::{
        OperatingProfile, ProfileTransition, ProfileTransitionPreflightRequest,
        ProfileTransitionRequest, ProfileTransitionState,
    },
};
use runinator_store::DatabaseImpl;
use runinator_ws_core::openapi::docs::{EndpointDoc, Example, endpoint};
use runinator_ws_core::validation::ValidatedJson;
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

pub async fn transition_profile<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(request): ValidatedJson<ProfileTransitionRequest>,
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
        .is_some_and(|transition| !transition.state.is_terminal())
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

pub async fn transition_preflight<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
    Extension(policy): Extension<Arc<RuntimePolicy>>,
    Extension(ctx): Extension<AuthContext>,
    Query(request): Query<ProfileTransitionPreflightRequest>,
) -> impl IntoResponse {
    if !ctx.is_platform_admin() {
        return (StatusCode::FORBIDDEN, "platform administrator required").into_response();
    }
    let operations = OperatingProfileOperations::new(db);
    match operations.preflight(policy.profile(), request.target).await {
        Ok(mut preflight) => {
            if request.target == OperatingProfile::Team {
                let snapshot = policy.snapshot();
                let licensed = matches!(
                    snapshot.license.state,
                    LicenseState::Valid | LicenseState::Grace
                ) && snapshot.license.claims.is_some_and(|claims| {
                    tier_authorizes(claims.tier, runinator_models::licensing::LicenseTier::Team)
                });
                if !licensed {
                    preflight.ready = false;
                    preflight
                        .blockers
                        .push("import a valid Team or Enterprise license first".into());
                }
            }
            (StatusCode::OK, Json(preflight)).into_response()
        }
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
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
    let mut transition = ProfileTransition {
        id: Uuid::now_v7(),
        source: OperatingProfile::Personal,
        target: OperatingProfile::Team,
        state: ProfileTransitionState::Requested,
        started_at: Utc::now(),
        blocker_count: 0,
        message: Some("preparing shared access".into()),
    };
    if let Err(error) = operations.persist_transition(&transition).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_transition(Some(transition.clone()));
    transition.state = ProfileTransitionState::ReconfiguringEdge;
    transition.message = Some("enabling authenticated shared access".into());
    if let Err(error) = operations.persist_transition(&transition).await {
        finish_failed(&operations, &policy, transition, error.to_string()).await;
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_transition(Some(transition.clone()));
    if let Err(error) = operations.persist_profile(OperatingProfile::Team).await {
        finish_failed(&operations, &policy, transition, error.to_string()).await;
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_profile(OperatingProfile::Team);
    let mut completed = transition;
    completed.state = ProfileTransitionState::Succeeded;
    completed.message = Some("Team is active; sign in with an administrator account".into());
    if let Err(error) = operations.persist_transition(&completed).await {
        finish_failed(&operations, &policy, completed, error.to_string()).await;
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_transition(Some(completed));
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
    let operations = OperatingProfileOperations::new(db.clone());
    if let Err(error) = operations.persist_transition(&transition).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
    policy.set_admissions_paused(true);
    policy.set_transition(Some(transition.clone()));
    let transition_id = transition.id;
    let accepted = transition.clone();
    tokio::spawn(async move {
        let operations = OperatingProfileOperations::new(db);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30 * 60);
        let mut last_active = usize::MAX;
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
                    finish_failed(&operations, &policy, transition, error.to_string()).await;
                    return;
                }
            };
            if active == 0 {
                let mut reconfiguring = transition.clone();
                reconfiguring.state = ProfileTransitionState::ReconfiguringEdge;
                reconfiguring.blocker_count = 0;
                reconfiguring.message =
                    Some("returning the control surface to local-only access".into());
                policy.set_transition(Some(reconfiguring.clone()));
                if let Err(error) = operations.persist_transition(&reconfiguring).await {
                    finish_failed(&operations, &policy, transition, error.to_string()).await;
                    return;
                }
                if let Err(error) = operations.revoke_all_sessions().await {
                    finish_failed(&operations, &policy, transition, error.to_string()).await;
                    return;
                }
                let disabled_agents = match operations.disable_remote_agents().await {
                    Ok(count) => count,
                    Err(error) => {
                        finish_failed(&operations, &policy, transition, error.to_string()).await;
                        return;
                    }
                };
                if let Err(error) = operations.persist_profile(OperatingProfile::Personal).await {
                    finish_failed(&operations, &policy, transition, error.to_string()).await;
                    return;
                }
                policy.set_profile(OperatingProfile::Personal);
                policy.set_admissions_paused(false);
                let mut completed = transition;
                completed.state = ProfileTransitionState::Succeeded;
                completed.blocker_count = 0;
                completed.message = Some(format!(
                    "local mode is active; collaborative data is retained and {disabled_agents} remote agent(s) were disconnected"
                ));
                if let Err(error) = operations.persist_transition(&completed).await {
                    finish_failed(&operations, &policy, completed, error.to_string()).await;
                    return;
                }
                policy.set_transition(Some(completed));
                return;
            }
            let mut progress = transition.clone();
            progress.blocker_count = active;
            policy.set_transition(Some(progress));
            if active != last_active {
                if let Some(progress) = policy.snapshot().transition {
                    let _ = operations.persist_transition(&progress).await;
                }
                last_active = active;
            }
            if tokio::time::Instant::now() >= deadline {
                finish_failed(
                    &operations,
                    &policy,
                    transition,
                    format!("timed out waiting for {active} active workflow runs"),
                )
                .await;
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    (StatusCode::ACCEPTED, Json(accepted)).into_response()
}

async fn finish_failed<T: DatabaseImpl>(
    operations: &OperatingProfileOperations<T>,
    policy: &RuntimePolicy,
    mut transition: ProfileTransition,
    message: String,
) {
    transition.state = ProfileTransitionState::Failed;
    transition.message = Some(message);
    policy.set_admissions_paused(false);
    let _ = operations.persist_transition(&transition).await;
    policy.set_transition(Some(transition));
}

pub async fn cancel_transition<T: DatabaseImpl>(
    Extension(db): Extension<Arc<T>>,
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
    if let Err(error) = OperatingProfileOperations::new(db)
        .persist_transition(&transition)
        .await
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
    }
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
            post(transition_profile::<T>).delete(cancel_transition::<T>),
        )
        .route(
            runinator_models::api_routes::API_SYSTEM_PROFILE_TRANSITION_PREFLIGHT,
            get(transition_preflight::<T>),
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
