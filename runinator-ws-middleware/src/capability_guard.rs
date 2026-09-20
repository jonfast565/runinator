use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use runinator_models::operating_profile::RuntimeCapability;

use crate::RuntimePolicy;

#[derive(Clone)]
pub struct CapabilityGuardState {
    pub policy: Arc<RuntimePolicy>,
    pub capability: RuntimeCapability,
}

#[cfg(test)]
#[path = "capability_guard_tests.rs"]
mod tests;

pub async fn capability_guard_middleware(
    State(state): State<CapabilityGuardState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if !state.policy.supports(state.capability) {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD)
        && !state.policy.paid_mutations_allowed()
    {
        return (
            StatusCode::PAYMENT_REQUIRED,
            "a valid Runinator license is required for this operation",
        )
            .into_response();
    }
    next.run(request).await
}
