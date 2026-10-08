use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use runinator_store::roles::{AuthStore, OrgStore, RbacStore, ReplicaStore};

use crate::RuntimePolicy;

pub struct LicenseLimitState<T> {
    pub policy: Arc<RuntimePolicy>,
    pub store: Arc<T>,
}

impl<T> Clone for LicenseLimitState<T> {
    fn clone(&self) -> Self {
        Self {
            policy: self.policy.clone(),
            store: self.store.clone(),
        }
    }
}

pub async fn license_limit_middleware<T: AuthStore + OrgStore + RbacStore + ReplicaStore>(
    State(state): State<LicenseLimitState<T>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if request.method() != Method::POST {
        return next.run(request).await;
    }
    let Some(claims) = state.policy.snapshot().license.claims else {
        return next.run(request).await;
    };
    let path = request.uri().path();
    let result = match path {
        "/users" => match claims.limits.users {
            Some(limit) => state
                .store
                .count_users()
                .await
                .map(|count| (count as u64, limit)),
            None => return next.run(request).await,
        },
        "/orgs" => match claims.limits.organizations {
            Some(limit) => state
                .store
                .list_orgs()
                .await
                .map(|items| (items.len() as u64, limit)),
            None => return next.run(request).await,
        },
        "/agents/enrollment_tokens" | "/agents/enroll" => match claims.limits.remote_agents {
            Some(limit) => state.store.list_service_accounts().await.map(|items| {
                (
                    items
                        .iter()
                        .filter(|item| item.name.starts_with("agent:"))
                        .count() as u64,
                    limit,
                )
            }),
            None => return next.run(request).await,
        },
        "/replicas/register" => match claims.limits.replicas {
            Some(limit) => state
                .store
                .fetch_replicas(None, None, Utc::now() - Duration::days(3650))
                .await
                .map(|items| (items.len() as u64, limit)),
            None => return next.run(request).await,
        },
        _ => return next.run(request).await,
    };
    match result {
        Ok((current, limit)) if current >= limit => (
            StatusCode::PAYMENT_REQUIRED,
            format!("license limit reached ({current}/{limit})"),
        )
            .into_response(),
        Ok(_) => next.run(request).await,
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}
