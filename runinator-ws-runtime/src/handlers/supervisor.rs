use crate::handlers::runs::compute_stale_seconds;
use crate::local_runtime_status_source::LocalRuntimeStatusSource;
use axum::{
    Extension, Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use runinator_models::{
    auth::AuthContext,
    rbac::{Action, ScopeRef},
};
use runinator_platform::errors::SendableError;
use runinator_ws_core::openapi::docs::{EndpointDoc, Example, endpoint};
use runinator_ws_middleware::authz::AuthContextExt;

pub async fn get_supervisor_status(
    Extension(ctx): Extension<AuthContext>,
    Extension(source): Extension<std::sync::Arc<dyn LocalRuntimeStatusSource>>,
) -> Response {
    if let Err(reply) = ctx.require_scope_action(Action::View, ScopeRef::PLATFORM) {
        return reply.into_reply().into_response();
    }
    status_reply(source.supervisor_status().await)
}
pub async fn get_local_runtime_status(
    Extension(ctx): Extension<AuthContext>,
    Extension(source): Extension<std::sync::Arc<dyn LocalRuntimeStatusSource>>,
) -> Response {
    if let Err(reply) = ctx.require_scope_action(Action::View, ScopeRef::PLATFORM) {
        return reply.into_reply().into_response();
    }
    status_reply(source.local_runtime_status().await)
}
fn status_reply(observation: Result<serde_json::Value, SendableError>) -> Response {
    match observation {
        Ok(mut body) => {
            if let Some(updated) = body.get("updated_at").and_then(serde_json::Value::as_str) {
                let stale = compute_stale_seconds(updated);
                body["stale_seconds"] = serde_json::json!(stale);
            }
            (StatusCode::OK, Json(body)).into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"configured":true,"error":error.to_string()})),
        )
            .into_response(),
    }
}

/// local runtime-host status endpoints.
pub fn routes(source: std::sync::Arc<dyn LocalRuntimeStatusSource>) -> axum::Router {
    use axum::routing::get;
    axum::Router::new()
        .route("/supervisor/status", get(get_supervisor_status))
        .route("/local-runtime/status", get(get_local_runtime_status))
        .layer(Extension(source))
}

/// the openapi entries for the routes above.
pub const DOCS: &[EndpointDoc] = &[
    endpoint!(
        "get",
        "/supervisor/status",
        "Local runtime",
        "Get local supervisor status",
        "Returns status for the local supervisor stack when the web service is running under it.",
        false,
        None,
        &[],
        200,
        "supervisor status",
        Example::Supervisor,
    ),
    endpoint!(
        "get",
        "/local-runtime/status",
        "Local runtime",
        "Get local runtime host status",
        "Returns logical component status for a standalone or supervisor-hosted local stack.",
        false,
        None,
        &[],
        200,
        "local runtime status",
        Example::Supervisor,
    ),
];
