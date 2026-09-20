//! authentication primitives + the request-gating middleware. authorization (resource grants) is a
//! Authentication resolves a credential to a live principal and current RBAC assignments.

use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{
        Request, StatusCode,
        header::{AUTHORIZATION, SEC_WEBSOCKET_PROTOCOL},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use runinator_models::auth::AuthContext;
use runinator_store::{
    RuntimeStore,
    roles::{AuthStore, RbacStore},
};
use uuid::Uuid;

// the crypto/token primitives live in the transport-agnostic `runinator-auth` crate; re-export the
// surface callers expect from `crate::auth` so handlers/router/server stay unchanged.
pub use runinator_auth::{
    AuthConfig, AuthOptions, hash_password, hash_secret, issue_access_token, new_api_key,
    new_refresh_token, verify_password,
};

/// state threaded into the auth middleware: config + db for API key/session lookups.
pub struct AuthState<T: AuthStore + RbacStore + RuntimeStore> {
    pub config: Arc<AuthConfig>,
    pub db: Arc<T>,
    pub policy: Arc<crate::RuntimePolicy>,
}

/// Browser WebSockets cannot set `Authorization`, so the web client puts its bearer credential in
/// the second offered subprotocol. The first, stable protocol is negotiated back by the server and
/// keeps the secret out of the URL, browser console, and typical access logs.
pub const WEBSOCKET_AUTH_PROTOCOL: &str = "runinator-auth";
pub const WEBSOCKET_TOKEN_PROTOCOL_PREFIX: &str = "runinator-token.";

// manual Clone: the fields are `Arc`, so cloning never requires `T: Clone` (the derive would).
impl<T: AuthStore + RbacStore + RuntimeStore> Clone for AuthState<T> {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            db: self.db.clone(),
            policy: self.policy.clone(),
        }
    }
}

// bridge the database to the auth library's storage trait so credential resolution lives in the lib.
impl<T: AuthStore + RbacStore + RuntimeStore> runinator_auth::CredentialStore for AuthState<T> {
    async fn api_key_by_prefix(
        &self,
        prefix: String,
    ) -> Option<runinator_models::auth::ApiKeyRecord> {
        self.db.fetch_api_key_by_prefix(prefix).await.ok().flatten()
    }

    async fn touch_api_key(&self, id: Uuid, last_used_at: i64) {
        let _ = self.db.touch_api_key(id, last_used_at).await;
    }

    async fn user_by_id(&self, id: Uuid) -> Option<runinator_models::auth::User> {
        self.db.fetch_user(id).await.ok().flatten()
    }

    async fn session_by_id(&self, id: Uuid) -> Option<runinator_models::auth::AuthSession> {
        self.db.fetch_session(id).await.ok().flatten()
    }

    async fn service_account_by_id(
        &self,
        id: Uuid,
    ) -> Option<runinator_models::rbac::ServiceAccount> {
        self.db.fetch_service_account(id).await.ok().flatten()
    }

    async fn role_assignments(
        &self,
        kind: runinator_models::auth::PrincipalKind,
        id: Uuid,
    ) -> Option<Vec<runinator_models::rbac::RoleAssignment>> {
        self.db.list_principal_role_assignments(kind, id).await.ok()
    }

    async fn organization_by_id(&self, id: Uuid) -> Option<runinator_models::orgs::Organization> {
        self.db.fetch_org(id).await.ok().flatten()
    }
}

// ---- request gating ----

/// paths reachable without a credential.
fn is_public_path(path: &str) -> bool {
    path.starts_with("/workspace-downloads/")
        || path.starts_with("/webhooks/orchestration/")
        || path.starts_with("/calendar/")
        || matches!(
            path,
            "/health"
                | "/ready"
                | "/metrics"
                | "/system/profile"
                | "/openapi.json"
                | "/docs"
                | "/auth/config"
                | "/auth/login"
                | "/auth/refresh"
                | "/agents/enroll"
        )
}

/// Pull a presented credential from standard HTTP headers, the browser WebSocket subprotocol, or
/// the legacy `?token=` query parameter. Keeping the query fallback preserves existing non-browser
/// clients while browser clients no longer place a bearer token in a URL.
fn extract_credential(req: &Request<Body>) -> Option<String> {
    if let Some(value) = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && let Some(rest) = value.strip_prefix("Bearer ")
    {
        return Some(rest.trim().to_string());
    }
    if let Some(value) = req.headers().get("x-api-key").and_then(|v| v.to_str().ok()) {
        return Some(value.trim().to_string());
    }
    if let Some(token) = websocket_subprotocol_credential(req) {
        return Some(token);
    }
    req.uri()
        .query()
        .and_then(|query| url_query_value(query, "token"))
}

fn websocket_subprotocol_credential(req: &Request<Body>) -> Option<String> {
    let protocols = req
        .headers()
        .get(SEC_WEBSOCKET_PROTOCOL)
        .and_then(|value| value.to_str().ok())?;
    let mut protocols = protocols.split(',').map(str::trim);

    while let Some(protocol) = protocols.next() {
        if protocol != WEBSOCKET_AUTH_PROTOCOL {
            continue;
        }
        return protocols
            .next()
            .and_then(|token| token.strip_prefix(WEBSOCKET_TOKEN_PROTOCOL_PREFIX))
            .filter(|token| !token.is_empty())
            .map(str::to_owned);
    }
    None
}

fn url_query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.to_string())
    })
}

/// gate every non-public request. when auth is disabled, inject a synthetic admin so existing
/// behavior is unchanged.
pub async fn auth_middleware<T: AuthStore + RbacStore + RuntimeStore>(
    State(state): State<AuthState<T>>,
    mut req: Request<Body>,
    next: Next,
) -> Response {
    if !state.policy.authentication_required() {
        req.extensions_mut()
            .insert(AuthContext::disabled_platform_admin());
        return next.run(req).await;
    }
    if is_public_path(req.uri().path()) {
        return next.run(req).await;
    }
    let Some(presented) = extract_credential(&req) else {
        return unauthorized("missing credential");
    };
    let Some(mut context) =
        runinator_auth::resolve_credential(&state.config, &state, &presented).await
    else {
        return unauthorized("invalid or expired credential");
    };
    // JWT principals carry their active org in the token; API key/service principals select one per
    // request via `X-Org-Id`. resolve the header's org here so downstream handlers see org context.
    if context.org_id.is_none()
        && let Some(org_id) = req
            .headers()
            .get("x-org-id")
            .and_then(|v| v.to_str().ok())
            .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
    {
        resolve_header_org(&state, &mut context, org_id).await;
    }
    if let Some(session_id) = context.session_id {
        let now = chrono::Utc::now();
        let stale_before = now - chrono::Duration::minutes(5);
        let user_agent = req
            .headers()
            .get(axum::http::header::USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.chars().take(512).collect());
        let ip_address = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip().to_string());
        let _ = state
            .db
            .touch_session_activity(session_id, now, stale_before, user_agent, ip_address)
            .await;
    }
    req.extensions_mut().insert(context);
    next.run(req).await
}

/// Bind an `X-Org-Id` only when a live assignment authorizes that organization.
async fn resolve_header_org<T: AuthStore + RbacStore + RuntimeStore>(
    state: &AuthState<T>,
    context: &mut AuthContext,
    org_id: Uuid,
) {
    let enabled = state
        .db
        .fetch_org(org_id)
        .await
        .ok()
        .flatten()
        .is_some_and(|org| !org.disabled);
    if enabled
        && (context.platform_role == Some(runinator_models::rbac::PlatformRole::Admin)
            || context.assignments.iter().any(|assignment| {
                assignment.scope.kind == runinator_models::rbac::ScopeKind::Organization
                    && assignment.scope.id == Some(org_id)
            }))
    {
        context.org_id = Some(org_id);
    }
}

fn unauthorized(message: &str) -> Response {
    (StatusCode::UNAUTHORIZED, message.to_string()).into_response()
}

#[cfg(test)]
mod credential_tests {
    use axum::{
        body::Body,
        http::{Request, header::SEC_WEBSOCKET_PROTOCOL},
    };

    use super::extract_credential;

    #[test]
    fn extracts_a_websocket_bearer_token_from_the_auth_subprotocol_pair() {
        let request = Request::builder()
            .uri("/ws/events")
            .header(
                SEC_WEBSOCKET_PROTOCOL,
                "runinator-auth, runinator-token.header.payload.signature",
            )
            .body(Body::empty())
            .expect("request");

        assert_eq!(
            extract_credential(&request).as_deref(),
            Some("header.payload.signature")
        );
    }

    #[test]
    fn continues_to_accept_legacy_websocket_query_tokens() {
        let request = Request::builder()
            .uri("/ws/events?token=legacy-token")
            .body(Body::empty())
            .expect("request");

        assert_eq!(
            extract_credential(&request).as_deref(),
            Some("legacy-token")
        );
    }
}
