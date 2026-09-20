use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use runinator_models::operating_profile::{OperatingProfile, RuntimeCapability};

use crate::RuntimePolicy;

pub async fn product_boundary_middleware(
    State(policy): State<Arc<RuntimePolicy>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if policy.profile() == OperatingProfile::Personal && !is_loopback(&request) {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    if let Some(capability) = required_capability(path)
        && !policy.supports(capability)
    {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    if request.method() != Method::GET
        && request.method() != Method::HEAD
        && requires_paid_entitlement(path)
        && !policy.paid_mutations_allowed()
    {
        return (
            StatusCode::PAYMENT_REQUIRED,
            "a valid Runinator license is required for this operation",
        )
            .into_response();
    }
    if policy.snapshot().admissions_paused && is_new_work_admission(request.method(), path) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "new work is paused while the operating profile changes",
        )
            .into_response();
    }
    next.run(request).await
}

fn is_loopback(request: &Request<Body>) -> bool {
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_none_or(|ConnectInfo(address)| address.ip().is_loopback())
}

fn required_capability(path: &str) -> Option<RuntimeCapability> {
    use RuntimeCapability::*;
    if path.starts_with("/auth/users")
        || path.starts_with("/auth/api-keys")
        || path.starts_with("/auth/service-accounts")
        || path.starts_with("/authz/")
        || path.starts_with("/billing/")
    {
        return Some(IdentityManagement);
    }
    if path.starts_with("/orgs") || path.starts_with("/teams") {
        return Some(Organizations);
    }
    if path.starts_with("/execution-profiles") {
        return Some(ExecutionProfiles);
    }
    if path.starts_with("/agents") {
        return Some(RemoteAgents);
    }
    if path.starts_with("/replicas") {
        return Some(ReplicaObservation);
    }
    if path.starts_with("/provisioning") {
        return Some(ReplicaScaling);
    }
    None
}

fn requires_paid_entitlement(path: &str) -> bool {
    required_capability(path).is_some() || is_new_work_admission(&Method::POST, path)
}

fn is_new_work_admission(method: &Method, path: &str) -> bool {
    if *method == Method::GET || *method == Method::HEAD || *method == Method::DELETE {
        return false;
    }
    path.starts_with("/runs")
        || path.starts_with("/pipelines/")
        || path.starts_with("/orchestrations/")
        || path.starts_with("/triggers/")
        || path.starts_with("/schedules/")
        || path.starts_with("/functions/invoke")
}
