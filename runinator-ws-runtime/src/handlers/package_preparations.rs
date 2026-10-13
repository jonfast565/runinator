use axum::{Extension, Json, extract::Path, http::StatusCode};
use runinator_engine::services::{CodePackages, PackagePreparations};
use runinator_models::auth::{AuthContext, Permission, ResourceType};
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, PackageStore, ReplicaStore},
};
use runinator_ws_core::{
    models::ApiResponse,
    openapi::docs::{EndpointDoc, Example, endpoint},
    responses::{api_error, not_found},
};
use runinator_ws_middleware::authz::{AuthorizationStore, AuthzChecker, IntoReply};
use std::sync::Arc;

pub async fn get_package_preparations<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore + ReplicaStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(preparations): Extension<Arc<PackagePreparations<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package): Path<String>,
) -> (StatusCode, Json<ApiResponse>) {
    let (namespace, name) = runinator_models::packages::split_qualified_package_name(&package);
    let detail = match service
        .fetch_package_detail(ctx.org_id, namespace.as_deref(), &name)
        .await
    {
        Ok(Some(detail)) if detail.package.archived_at.is_none() => detail,
        Ok(_) => return not_found("Code package not found"),
        Err(error) => return api_error(error.to_string()),
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(
            ResourceType::CodePackage,
            detail.package.id,
            Permission::View,
        )
        .await
    {
        return reply.into_reply();
    }
    match preparations.list(&detail, ctx.org_id).await {
        Ok(records) => (
            StatusCode::OK,
            Json(ApiResponse::PackagePreparations(records)),
        ),
        Err(error) => api_error(error.to_string()),
    }
}

pub fn routes<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore + ReplicaStore,
>(
    pool: Arc<T>,
) -> axum::Router {
    axum::Router::new().route(
        "/packages/{package}/preparations",
        axum::routing::get(get_package_preparations::<T>).layer(Extension(pool)),
    )
}
pub const DOCS: &[EndpointDoc] = &[endpoint!(
    "get",
    "/packages/{package}/preparations",
    "Packages",
    "Observe package preparation",
    "Latest per-worker observations of normal package preparation. Readiness is local to one worker and cache identity; stale and absent reports do not establish readiness.",
    false,
    None,
    &[],
    200,
    "worker preparation observations",
    Example::None
)];
