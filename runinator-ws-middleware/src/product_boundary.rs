use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use runinator_models::operating_profile::OperatingProfile;

use crate::RuntimePolicy;

#[cfg(test)]
#[path = "product_boundary_tests.rs"]
mod tests;

pub async fn product_boundary_middleware(
    State(policy): State<Arc<RuntimePolicy>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if policy.profile() == OperatingProfile::Personal && !is_loopback(&request) {
        return (StatusCode::NOT_FOUND, "not found").into_response();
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
        .is_some_and(|ConnectInfo(address)| address.ip().is_loopback())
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
