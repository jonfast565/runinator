//! Shared HTTP policy for deliberate control of orchestration-managed runs.
use axum::{Json, http::StatusCode};
use runinator_models::auth::AuthContext;
use runinator_platform::validation::Validate;
use runinator_ws_core::{
    models::{ApiResponse, ManagedRunOverrideRequest},
    responses::bad_request,
};
use std::future::Future;

/// Authorize and validate before recording; a duplicate must never reach the control action.
pub async fn authorize_managed_run_override<'a, F, Fut>(
    ctx: &AuthContext,
    target: &str,
    request: Option<&'a ManagedRunOverrideRequest>,
    record: F,
) -> Result<(), (StatusCode, Json<ApiResponse>)>
where
    F: FnOnce(&'a str, &'a str) -> Fut,
    Fut: Future<Output = Result<bool, (StatusCode, Json<ApiResponse>)>>,
{
    if !ctx.is_platform_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ApiResponse::ApiError(
                runinator_ws_core::models::ApiError::new(format!(
                    "Only a platform administrator may force a managed {target} run control"
                )),
            )),
        ));
    }
    let reason = request
        .and_then(|request| request.reason.as_deref())
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .ok_or_else(|| bad_request("A force override requires a non-empty reason"))?;
    let key = request
        .and_then(|request| request.idempotency_key.as_deref())
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .ok_or_else(|| bad_request("A force override requires an idempotency key"))?;
    if let Some(request) = request {
        request
            .validate()
            .map_err(|error| bad_request(error.to_string()))?;
    }
    let applied = record(reason, key).await?;
    if !applied {
        return Err((
            StatusCode::CONFLICT,
            Json(ApiResponse::ApiError(
                runinator_ws_core::models::ApiError::new(
                    "This force override idempotency key was already used",
                ),
            )),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "managed_run_override_tests.rs"]
mod tests;
