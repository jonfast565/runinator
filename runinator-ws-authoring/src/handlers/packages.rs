//! code packages: publishing source, promoting it, and serving authorized source archives.
//!
//! the two halves of the surface have different shapes on purpose. everything about packages,
//! versions, exports, and aliases is ordinary json; the artifact endpoints move raw bytes, because
//! a package archive is a blob the client already addressed by digest and buffering it into a json
//! envelope on the way past would double it in memory for no gain.
//!
//! upload comes before publish rather than in one request: the digest is computed client-side, so a
//! republish of unchanged code can skip the upload entirely once the server says it already holds
//! those bytes.

use std::sync::Arc;

use axum::{
    Extension, Json,
    body::Body,
    extract::Path,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use runinator_hash::is_valid_digest;
use runinator_models::auth::AuthContext;
use runinator_models::auth::Permission;
use runinator_models::auth::ResourceType;
use runinator_models::packages::ARTIFACT_MEDIA_TYPE;
use runinator_models::packages::CodePackage;
use runinator_models::packages::NewPackageVersion;
use runinator_models::packages::PackageVersionRef;
use runinator_models::rbac::Action;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::identifier;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, ExecutionProfileStore, PackageStore},
};
use serde::Deserialize;
use uuid::Uuid;

use runinator_engine::services::CodePackages;
use runinator_ws_core::ValidatedJson;
use runinator_ws_core::models::ApiResponse;
use runinator_ws_core::openapi::docs::{EndpointDoc, Example, endpoint, json_body};
use runinator_ws_core::responses::{api_error, bad_request, not_found};
use runinator_ws_middleware::authz::{AuthContextExt, AuthorizationStore, AuthzChecker, IntoReply};

/// list packages visible to the caller.
pub async fn get_packages<T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
) -> (StatusCode, Json<ApiResponse>) {
    let visible = match AuthzChecker::new(db.as_ref(), &ctx)
        .visible_resource_ids(ResourceType::CodePackage)
        .await
    {
        Ok(visible) => visible,
        Err(reply) => return reply.into_reply(),
    };
    match service.list().await {
        Ok(packages) => {
            let packages: Vec<_> = packages
                .into_iter()
                .filter(|package| {
                    package.archived_at.is_none()
                        && visible.as_ref().is_none_or(|ids| ids.contains(&package.id))
                })
                .collect();
            (StatusCode::OK, Json(ApiResponse::CodePackageList(packages)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

/// the flattened catalog of every published export.
///
/// this is what an offline compile is handed, so it lists every *version*'s exports rather than
/// only the current release: a workflow pinned to version 2 must still type-check after version 3
/// ships.
pub async fn get_package_catalog<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
) -> (StatusCode, Json<ApiResponse>) {
    let packages = match service.list().await {
        Ok(packages) => packages,
        Err(err) => return api_error(err.to_string()),
    };
    let visible = match AuthzChecker::new(db.as_ref(), &ctx)
        .visible_resource_ids(ResourceType::CodePackage)
        .await
    {
        Ok(None) => packages
            .iter()
            .map(|package| package.id)
            .collect::<Vec<_>>(),
        Ok(Some(ids)) => ids.into_iter().collect(),
        Err(reply) => return reply.into_reply(),
    };
    match service.catalog().await {
        Ok(entries) => {
            let entries: Vec<_> = entries
                .into_iter()
                .filter(|entry| visible.contains(&entry.package_id))
                .collect();
            (StatusCode::OK, Json(ApiResponse::PackageCatalog(entries)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

/// Regenerate source contracts without executing authored code or environment setup.
pub async fn regenerate_package_schema<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(request): ValidatedJson<runinator_models::packages::PackageSchemaRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_scope_action(Action::PackagesManage, ctx.selected_scope()) {
        return reply.into_reply();
    }
    let package = match request.package() {
        Ok(package) => package,
        Err(error) => return bad_request(error.to_string()),
    };
    let existing = match service
        .fetch_package(ctx.org_id, package.namespace.as_deref(), &package.name)
        .await
    {
        Ok(existing) => existing,
        Err(error) => return api_error(error.to_string()),
    };
    if let Some(package) = existing
        && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_resource(ResourceType::CodePackage, package.id, Permission::Edit)
            .await
    {
        return reply.into_reply();
    }
    match CodePackages::<T>::regenerate_schema(request).await {
        Ok(result) => (
            StatusCode::OK,
            Json(ApiResponse::JsonValue(
                runinator_models::value::Value::encode(&result).expect("schema result is JSON"),
            )),
        ),
        Err(error) => bad_request(error.to_string()),
    }
}

/// publish one version of a package.
pub async fn publish_package<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore + ExecutionProfileStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(mut request): ValidatedJson<NewPackageVersion>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_scope_action(Action::PackagesManage, ctx.selected_scope()) {
        return reply.into_reply();
    }
    // the owning org is the caller's, never the request's: a manifest that named an org would be
    // publishing into a tenant the publisher may not belong to.
    request.package.org_id = ctx.org_id;
    let existing = match service
        .fetch_package(
            ctx.org_id,
            request.package.namespace.as_deref(),
            &request.package.name,
        )
        .await
    {
        Ok(existing) => existing,
        Err(err) => return api_error(err.to_string()),
    };
    if let Some(package) = existing.as_ref()
        && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_resource(ResourceType::CodePackage, package.id, Permission::Edit)
            .await
    {
        return reply.into_reply();
    }
    if !is_valid_digest(&request.artifact_digest) {
        return bad_request(format!(
            "'{}' is not a sha256 artifact digest",
            request.artifact_digest
        ));
    }
    if request.exports.is_empty() {
        return bad_request("a version must declare at least one export");
    }
    match service.publish(&request).await {
        Ok(version) => {
            if existing.is_none()
                && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
                    .grant_resource_owner(ResourceType::CodePackage, version.package_id)
                    .await
            {
                return reply.into_reply();
            }
            (StatusCode::OK, Json(ApiResponse::PackageVersion(version)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

/// one package with its versions, aliases, and current exports.
pub async fn get_package<T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package): Path<String>,
) -> (StatusCode, Json<ApiResponse>) {
    let (namespace, name) = runinator_models::packages::split_qualified_package_name(&package);
    match service
        .fetch_package_detail(ctx.org_id, namespace.as_deref(), &name)
        .await
    {
        // an archived package reads as absent, the same way the list endpoint filters it out.
        // deleting is an archive rather than a row removal so a restore can bring it back, but that
        // is a property of how deletion is *stored* — to every reader the package is gone, and a
        // deleted package that still answered a fetch would be a delete that did not delete.
        Ok(Some(detail)) if detail.package.archived_at.is_some() => {
            not_found(format!("code package '{package}' not found"))
        }
        Ok(Some(detail)) => {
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
            (StatusCode::OK, Json(ApiResponse::CodePackage(detail)))
        }
        Ok(None) => not_found(format!("code package '{package}' not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// delete a package and everything under it.
pub async fn delete_package<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package): Path<String>,
) -> (StatusCode, Json<ApiResponse>) {
    let found = match resolve_package(&service, &ctx, &package).await {
        Ok(Some(found)) => found,
        Ok(None) => return not_found(format!("code package '{package}' not found")),
        Err(err) => return api_error(err.to_string()),
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(ResourceType::CodePackage, found.id, Permission::Own)
        .await
    {
        return reply.into_reply();
    }
    match service.archive(found.id).await {
        Ok(true) => (
            StatusCode::OK,
            Json(ApiResponse::JsonValue(runinator_models::json!({
                "archived": true,
                "package": package,
            }))),
        ),
        Ok(false) => not_found(format!("code package '{package}' not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// restore an archived package.
pub async fn restore_package<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore + ExecutionProfileStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package): Path<String>,
) -> (StatusCode, Json<ApiResponse>) {
    let (namespace, name) = runinator_models::packages::split_qualified_package_name(&package);
    let found = match service
        .fetch_package(ctx.org_id, namespace.as_deref(), &name)
        .await
    {
        Ok(Some(found)) if found.archived_at.is_some() => found,
        Ok(_) => return not_found(format!("archived code package '{package}' not found")),
        Err(err) => return api_error(err.to_string()),
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(ResourceType::CodePackage, found.id, Permission::Own)
        .await
    {
        return reply.into_reply();
    }
    match service.restore(found.id).await {
        Ok(true) => (
            StatusCode::OK,
            Json(ApiResponse::JsonValue(runinator_models::json!({
                "restored": true,
                "package": package,
            }))),
        ),
        Ok(false) => not_found(format!("archived code package '{package}' not found")),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn move_package<T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<MovePackageRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if request.name.trim().is_empty()
        || request
            .namespace
            .as_deref()
            .is_some_and(|namespace| namespace.trim().is_empty())
    {
        return bad_request("code package name and namespace segments must not be empty");
    }
    let found = match service.list().await {
        Ok(packages) => packages
            .into_iter()
            .find(|package| package.id == package_id),
        Err(err) => return api_error(err.to_string()),
    };
    let Some(found) = found else {
        return not_found("code package not found");
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(ResourceType::CodePackage, found.id, Permission::Edit)
        .await
    {
        return reply.into_reply();
    }
    let namespace = request
        .namespace
        .map(|namespace| namespace.trim().to_string());
    match service
        .move_package(package_id, namespace, request.name.trim().to_string())
        .await
    {
        Ok(Some(package)) => (
            StatusCode::OK,
            Json(ApiResponse::JsonValue(
                serde_json::to_value(package).unwrap_or_default().into(),
            )),
        ),
        Ok(None) => not_found("code package not found"),
        Err(err) => bad_request(err.to_string()),
    }
}

/// point an alias at a version.
pub async fn set_package_alias<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(package): Path<String>,
    ValidatedJson(request): ValidatedJson<SetPackageAliasRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    let found = match resolve_package(&service, &ctx, &package).await {
        Ok(Some(found)) => found,
        Ok(None) => return not_found(format!("code package '{package}' not found")),
        Err(err) => return api_error(err.to_string()),
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(ResourceType::CodePackage, found.id, Permission::Edit)
        .await
    {
        return reply.into_reply();
    }
    let target = match (&request.version, &request.from_alias) {
        (Some(_), Some(_)) => {
            return bad_request("name the target by version or by from_alias, not both");
        }
        (Some(version), None) => PackageVersionRef::Exact(*version),
        (None, Some(alias)) => PackageVersionRef::Alias(alias.clone()),
        // no target at all means the newest published version, which is what a release promotion
        // reaches for and saves the caller a round trip to look the number up.
        (None, None) => match service.newest_version(found.id).await {
            Ok(Some(version)) => PackageVersionRef::Exact(version),
            Ok(None) => return bad_request("package has no published versions"),
            Err(err) => return api_error(err.to_string()),
        },
    };
    match service.set_alias(found.id, &request.alias, &target).await {
        Ok(alias) => (StatusCode::OK, Json(ApiResponse::PackageAlias(alias))),
        Err(err) => api_error(err.to_string()),
    }
}

/// delete an alias, leaving the version it named untouched.
pub async fn delete_package_alias<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path((package, alias)): Path<(String, String)>,
) -> (StatusCode, Json<ApiResponse>) {
    let found = match resolve_package(&service, &ctx, &package).await {
        Ok(Some(found)) => found,
        Ok(None) => return not_found(format!("code package '{package}' not found")),
        Err(err) => return api_error(err.to_string()),
    };
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(ResourceType::CodePackage, found.id, Permission::Edit)
        .await
    {
        return reply.into_reply();
    }
    match service.delete_alias(found.id, &alias).await {
        Ok(true) => (
            StatusCode::OK,
            Json(ApiResponse::JsonValue(runinator_models::json!({
                "deleted": true,
                "alias": alias,
            }))),
        ),
        Ok(false) => not_found(format!("alias '{alias}' not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// everything a worker needs to run one export: its handler, runtime, limits, and artifact digest.
///
/// the invocation path's single read. a version is immutable, so a worker caches the answer for as
/// long as it caches the code, and a promotion never changes what an already-dispatched action runs.
pub async fn resolve_package_export<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(export_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_system_role(&[
        runinator_models::rbac::SystemRole::Worker,
        runinator_models::rbac::SystemRole::Agent,
    ]) {
        return reply.into_reply();
    }
    if !package_export_visible(db.as_ref(), &service, &ctx, export_id).await {
        return not_found(format!("function export {export_id} not found"));
    }
    match service.resolve_invocation_target(export_id).await {
        Ok(Some(target)) => (
            StatusCode::OK,
            Json(ApiResponse::PackageInvocationTarget(Box::new(target))),
        ),
        Ok(None) => not_found(format!("function export {export_id} not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// the artifact record for a digest, or 404. this is the "do I need to upload?" probe.
pub async fn get_package_artifact<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(digest): Path<String>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_scope_action(Action::PackagesManage, ctx.selected_scope()) {
        return reply.into_reply();
    }
    if !is_valid_digest(&digest) {
        return bad_request(format!("'{digest}' is not a sha256 artifact digest"));
    }
    match service.fetch_artifact(&digest).await {
        Ok(Some(artifact)) => (StatusCode::OK, Json(ApiResponse::PackageArtifact(artifact))),
        Ok(None) => not_found(format!("artifact {digest} not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// upload package bytes under their digest. re-uploading bytes already stored is a no-op.
pub async fn upload_package_artifact<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(_db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(digest): Path<String>,
    body: axum::body::Bytes,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_scope_action(Action::PackagesManage, ctx.selected_scope()) {
        return reply.into_reply();
    }
    if !is_valid_digest(&digest) {
        return bad_request(format!("'{digest}' is not a sha256 artifact digest"));
    }
    match service.put_artifact_if_absent(&digest, body.to_vec()).await {
        Ok(artifact) => (StatusCode::OK, Json(ApiResponse::PackageArtifact(artifact))),
        Err(err) => api_error(err.to_string()),
    }
}

/// stream source bytes through the stored package's view permission.
pub async fn download_package_artifact<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(service): Extension<Arc<CodePackages<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(digest): Path<String>,
) -> Response {
    if !is_valid_digest(&digest) {
        return (
            StatusCode::BAD_REQUEST,
            format!("'{digest}' is not a sha256 artifact digest"),
        )
            .into_response();
    }
    if !package_artifact_visible(db.as_ref(), &service, &ctx, &digest).await {
        return (StatusCode::NOT_FOUND, "artifact not found").into_response();
    }
    let content = match service.open_artifact(&digest).await {
        Ok(content) => content,
        Err(err) => return (StatusCode::NOT_FOUND, err.to_string()).into_response(),
    };
    let length = content.size_bytes;
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(content.body));
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, ARTIFACT_MEDIA_TYPE)
        .header(header::CONTENT_LENGTH, length)
        // workers cache by digest themselves; HTTP caches must not bypass a revoked source grant.
        .header(header::CACHE_CONTROL, "private, no-store")
        .header(header::ETAG, format!("\"{digest}\""))
        .body(body)
        .unwrap_or_else(|_| {
            (StatusCode::INTERNAL_SERVER_ERROR, "response build failed").into_response()
        })
}

async fn package_export_visible<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    db: &T,
    service: &CodePackages<T>,
    ctx: &AuthContext,
    export_id: Uuid,
) -> bool {
    let Ok(Some(package)) = service.export_package(export_id).await else {
        return false;
    };
    AuthzChecker::new(db, ctx)
        .require_resource(ResourceType::CodePackage, package.id, Permission::View)
        .await
        .is_ok()
}

async fn package_artifact_visible<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore,
>(
    db: &T,
    service: &CodePackages<T>,
    ctx: &AuthContext,
    digest: &str,
) -> bool {
    let Ok(packages) = service.packages_with_artifact(digest).await else {
        return false;
    };
    for package in packages {
        if AuthzChecker::new(db, ctx)
            .require_resource(ResourceType::CodePackage, package.id, Permission::View)
            .await
            .is_ok()
        {
            return true;
        }
    }
    false
}

async fn resolve_package<T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore>(
    service: &CodePackages<T>,
    ctx: &AuthContext,
    package: &str,
) -> Result<Option<CodePackage>, runinator_platform::errors::SendableError> {
    let (namespace, name) = runinator_models::packages::split_qualified_package_name(package);
    let found = service
        .fetch_package(ctx.org_id, namespace.as_deref(), &name)
        .await?;
    Ok(found.filter(|package| package.archived_at.is_none()))
}

/// the code-package endpoints.
pub fn routes<
    T: AuthorizationStore + PackageStore + DefinitionStore + EngineStore + ExecutionProfileStore,
>(
    pool: std::sync::Arc<T>,
) -> axum::Router {
    use axum::Extension;
    use axum::routing::{delete, get, post};
    axum::Router::new()
        .route(
            "/packages",
            get(get_packages::<T>)
                .post(publish_package::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            "/packages/schema",
            post(regenerate_package_schema::<T>)
                .layer::<_, std::convert::Infallible>(axum::extract::DefaultBodyLimit::max(
                    128 * 1024 * 1024,
                ))
                .layer(Extension(pool.clone())),
        )
        .route(
            "/packages/catalog",
            get(get_package_catalog::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/packages/{package}",
            get(get_package::<T>)
                .delete(delete_package::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            "/code_packages/{package_id}",
            axum::routing::patch(move_package::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/packages/{package}/restore",
            post(restore_package::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/packages/{package}/aliases",
            post(set_package_alias::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/packages/{package}/aliases/{alias}",
            delete(delete_package_alias::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/package_exports/{export_id}",
            get(resolve_package_export::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/package_artifacts/{digest}",
            get(get_package_artifact::<T>)
                .post(upload_package_artifact::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            "/package_artifacts/{digest}/content",
            get(download_package_artifact::<T>).layer(Extension(pool.clone())),
        )
}

/// the openapi entries for the routes above.
pub const DOCS: &[EndpointDoc] = &[
    endpoint!(
        "post",
        "/packages/schema",
        "Packages",
        "Regenerate package schemas",
        "Passively analyzes Python/Rust types or source contract comments for every supported language and returns the canonical manifest with updated export and provider schemas.",
        false,
        json_body(
            "Manifest and relative authored source files.",
            Example::PackageSchemaRequest
        ),
        &[],
        200,
        "schemas regenerated",
        Example::PackageSchemaResult
    ),
    endpoint!(
        "get",
        "/packages",
        "Packages",
        "List code packages",
        "Lists packaged-code packages visible to the caller.",
        false,
        None,
        &[],
        200,
        "code packages",
        Example::CodePackageList,
    ),
    endpoint!(
        "post",
        "/packages",
        "Packages",
        "Publish a package version",
        "Publishes one immutable version of a package. The artifact named by `artifact_digest` \
         must already be uploaded.",
        false,
        json_body("Publish request.", Example::PackagePublish),
        &[],
        200,
        "version published",
        Example::PackageVersion,
    ),
    endpoint!(
        "get",
        "/packages/catalog",
        "Packages",
        "List published exports",
        "Lists every published export as a flattened catalog entry, which is what an offline \
         compile is handed to type a code-package call.",
        false,
        None,
        &[],
        200,
        "catalog entries",
        Example::PackageCatalog,
    ),
    endpoint!(
        "get",
        "/packages/{package}",
        "Packages",
        "Show a code package",
        "Returns one package with its versions, aliases, and the exports of its default alias.",
        false,
        None,
        &[],
        200,
        "code package",
        Example::CodePackage,
    ),
    endpoint!(
        "delete",
        "/packages/{package}",
        "Packages",
        "Delete a code package",
        "Archives a package and every version, export, and alias under it. The rows are kept so \
         the package can be restored; to every reader it is gone.",
        false,
        None,
        &[],
        200,
        "package deleted",
        Example::None,
    ),
    endpoint!(
        "post",
        "/packages/{package}/restore",
        "Packages",
        "Restore a deleted code package",
        "Reactivates a package that was deleted, along with its versions, exports, and aliases. \
         Fails with 404 when no archived package of that name exists.",
        false,
        None,
        &[],
        200,
        "package restored",
        Example::None,
    ),
    endpoint!(
        "post",
        "/packages/{package}/aliases",
        "Packages",
        "Move an alias",
        "Points an alias at a version, by number, by another alias, or at the newest version.",
        false,
        json_body("Alias target.", Example::PackageAliasRequest),
        &[],
        200,
        "alias moved",
        Example::PackageAlias,
    ),
    endpoint!(
        "delete",
        "/packages/{package}/aliases/{alias}",
        "Packages",
        "Delete an alias",
        "Deletes an alias. The version it pointed at is untouched.",
        false,
        None,
        &[],
        200,
        "alias deleted",
        Example::None,
    ),
    endpoint!(
        "get",
        "/package_exports/{export_id}",
        "Packages",
        "Resolve an export",
        "Returns the handler, runtime, limits, and artifact digest a worker needs to run one \
         export. A version is immutable, so this answer is cacheable indefinitely.",
        false,
        None,
        &[],
        200,
        "invocation target",
        Example::PackageInvocationTarget,
    ),
    endpoint!(
        "get",
        "/package_artifacts/{digest}",
        "Packages",
        "Show an artifact",
        "Returns the artifact record for a digest, or 404 when those bytes have not been uploaded.",
        false,
        None,
        &[],
        200,
        "artifact record",
        Example::PackageArtifact,
    ),
    endpoint!(
        "post",
        "/package_artifacts/{digest}",
        "Packages",
        "Upload an artifact",
        "Uploads package archive bytes under their sha-256 digest. The digest is verified against \
         the bytes; re-uploading bytes already stored is a no-op.",
        false,
        Some(runinator_ws_core::openapi::docs::RequestDoc {
            description: "The package archive, as raw bytes.",
            example: Example::None,
            content_type: ARTIFACT_MEDIA_TYPE,
        }),
        &[],
        200,
        "artifact stored",
        Example::PackageArtifact,
    ),
    endpoint!(
        "get",
        "/package_artifacts/{digest}/content",
        "Packages",
        "Download an artifact",
        "Streams source archive bytes for an authorized package viewer or worker. Access inherits \
         through a stored package version that owns this digest.",
        false,
        None,
        &[],
        200,
        "artifact bytes",
        Example::None,
    ),
];

mod set_package_alias_request;
pub use set_package_alias_request::SetPackageAliasRequest;

mod move_package_request;
pub use move_package_request::MovePackageRequest;
