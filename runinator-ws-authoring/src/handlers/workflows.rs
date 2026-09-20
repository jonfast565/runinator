use std::sync::Arc;
use uuid::Uuid;

use axum::{
    Extension, Json,
    extract::{Path, Query},
    http::StatusCode,
};
use runinator_models::{
    auth::{AuthContext, Permission, PrincipalKind, ResourceType},
    operating_profile::OperatingProfile,
    rbac::{ScopeKind, ScopeRef},
    value::Value,
    workflows::{WorkflowDefinition, WorkflowDuplicateRequest, WorkflowSimulateRequest},
};
use runinator_store::{
    RuntimeStore,
    roles::{
        DefinitionStore, ExecutionProfileStore, FunctionStore, NotificationStore, ScheduleStore,
        WorkflowVmStore,
    },
};
use serde::Deserialize;

use runinator_engine::services::WorkflowAuthoring;
use runinator_ws_core::openapi::docs::{
    EndpointDoc, Example, WORKFLOW_FILTERS, endpoint, json_body,
};
use runinator_ws_core::responses::{api_error, bad_request, not_found, validation_error};
use runinator_ws_core::{ValidatedJson, models::ApiResponse};
use runinator_ws_middleware::authz::AuthContextExt;
use runinator_ws_middleware::authz::{AuthorizationStore, AuthzChecker};

fn rexrap_boundary_error(workflow: &WorkflowDefinition) -> Option<String> {
    if !workflow.definition.defs.is_empty() {
        return Some(
            "workflow $defs are not portable; expand them into REXRAP-authored nodes before saving"
                .into(),
        );
    }
    if let Some(key) = workflow
        .definition
        .extra
        .keys()
        .find(|key| key.as_str() != "ui")
    {
        return Some(format!(
            "workflow definition field '{key}' is not representable in REXRAP"
        ));
    }
    for reserved in ["managed_by", "namespace", "function"] {
        if workflow.definition.metadata.get(reserved).is_some() {
            return Some(format!(
                "workflow metadata key '{reserved}' is reserved for generated state"
            ));
        }
    }
    None
}

fn personal_profile_error(
    profile: OperatingProfile,
    workflow: &WorkflowDefinition,
) -> Option<String> {
    if profile != OperatingProfile::Personal {
        return None;
    }
    let uses_profile = workflow.definition.nodes.iter().any(|node| {
        node.action
            .as_ref()
            .is_some_and(|action| action.execution_profile.is_some())
            || node
                .compensation
                .as_ref()
                .is_some_and(|action| action.execution_profile.is_some())
    });
    uses_profile.then(|| {
        "execution profiles are unavailable in the personal operating profile; use direct machine execution or restart in team mode".into()
    })
}

fn publication_error(
    error: runinator_models::errors::SendableError,
) -> (StatusCode, Json<ApiResponse>) {
    match runinator_models::errors::extract_error_code(error.as_ref()).as_deref() {
        Some("RUNI172") => bad_request(error.to_string()),
        Some("RUNI516") => (StatusCode::CONFLICT, bad_request(error.to_string()).1),
        _ => api_error(error.to_string()),
    }
}

pub async fn upsert_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore
        + ExecutionProfileStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(host): Extension<Arc<dyn runinator_adapter_client::AdapterHostClient>>,
    Extension(ctx): Extension<AuthContext>,
    Extension(policy): Extension<Arc<runinator_ws_middleware::RuntimePolicy>>,
    Query(options): Query<WorkflowPublishOptions>,
    ValidatedJson(mut workflow): ValidatedJson<WorkflowDefinition>,
) -> (StatusCode, Json<ApiResponse>) {
    // updating an existing workflow requires edit; creating one stamps the creator as owner.
    let is_update = workflow.id.is_some();
    if let Some(id) = workflow.id {
        if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_workflow(id, Permission::Edit)
            .await
        {
            return reply;
        }
        // preserve the stored org on update so a client cannot re-tenant a workflow by editing it.
        workflow.org_id = match authoring.fetch(id).await {
            Ok(Some(existing)) => existing.org_id,
            Ok(None) => workflow.org_id,
            Err(err) => return api_error(err.to_string()),
        };
    } else {
        // a new workflow is owned by the creator's active org (None = platform-global).
        workflow.org_id = ctx.org_id;
        // An HTTP create is not a pack reconciliation. Minting the id here prevents an id-less
        // stable key from resolving to (and silently updating) an existing workflow.
        workflow.id = Some(Uuid::now_v7());
    }
    if let Some(metadata) = workflow.definition.metadata.as_object_mut() {
        // artifact pins are derived again during preparation; never accept a caller's cached ids.
        metadata.remove("artifact_refs");
    }
    if let Some(error) = rexrap_boundary_error(&workflow) {
        return bad_request(error);
    }
    if let Some(error) = personal_profile_error(policy.profile(), &workflow) {
        return bad_request(error);
    }
    if let Some(error) =
        super::adapters::ingress_scope_unreachable(host.as_ref(), &workflow.definition.metadata)
            .await
    {
        return bad_request(error);
    }
    let workflows = match authoring.list().await {
        Ok(workflows) => workflows,
        Err(err) => return api_error(err.to_string()),
    };
    let strict_identity = !is_update || workflow.key.is_some() || workflow.namespace.is_some();
    if let Some(error) = workflow_identity_error(&workflow, &workflows, strict_identity) {
        return bad_request(error);
    }
    let workflow = match authoring.prepare(&workflow).await {
        Ok(workflow) => workflow,
        Err(err) => return api_error(err.to_string()),
    };
    let tenant = ctx
        .org_id
        .and_then(|id| ScopeRef::new(ScopeKind::Organization, Some(id)))
        .unwrap_or(ScopeRef::PLATFORM);
    let prospective_owner = if tenant.kind == ScopeKind::Platform {
        ScopeRef::PLATFORM
    } else {
        match (ctx.kind, ctx.principal_id) {
            (PrincipalKind::User, Some(id)) => ScopeRef::new(ScopeKind::User, Some(id)).unwrap(),
            _ => tenant,
        }
    };
    let workflow_id = workflow
        .id
        .expect("HTTP workflow writes assign an id before preparation");
    for (dependency_type, dependency_id) in authoring.dependency_refs(&workflow) {
        if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_resource(dependency_type, dependency_id, Permission::Run)
            .await
        {
            return reply;
        }
        let permitted = if is_update {
            runinator_store::resource_access::resource_can_consume(
                db.as_ref(),
                ResourceType::Workflow,
                workflow_id,
                dependency_type,
                dependency_id,
            )
            .await
        } else {
            runinator_store::resource_access::owner_can_consume(
                db.as_ref(),
                prospective_owner,
                tenant,
                dependency_type,
                dependency_id,
            )
            .await
        };
        match permitted {
            Ok(true) => {}
            Ok(false) => {
                return bad_request(format!(
                    "workflow is not permitted to use {} {dependency_id}",
                    dependency_type.as_str()
                ));
            }
            Err(err) => return api_error(err.to_string()),
        }
    }
    let mut author = ctx.revision_author();
    if options.contract_override_reason.is_some() {
        if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_workflow(workflow_id, Permission::Own)
            .await
        {
            return reply;
        }
        author.contract_override_reason = options.contract_override_reason;
    }
    match authoring.save_prepared(&workflow, &author).await {
        Ok(workflow) => {
            if !is_update
                && let Some(id) = workflow.id
                && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx).grant_owner(id).await
            {
                return reply;
            }
            (StatusCode::OK, Json(ApiResponse::Workflow(workflow)))
        }
        Err(err) => publication_error(err),
    }
}

#[cfg(test)]
#[path = "workflows_tests.rs"]
mod tests;

pub(crate) fn workflow_identity_error(
    workflow: &WorkflowDefinition,
    existing: &[WorkflowDefinition],
    strict: bool,
) -> Option<String> {
    if strict {
        let Some(namespace) = workflow
            .namespace
            .as_deref()
            .filter(|namespace| !namespace.trim().is_empty())
        else {
            return Some("workflow namespace is required".into());
        };
        let Some(key) = workflow.key.as_deref().filter(|key| !key.trim().is_empty()) else {
            return Some("workflow stable key is required".into());
        };

        if !namespace.split('.').all(is_rexrap_identifier) {
            return Some("workflow namespace must be a dotted REXRAP identifier path".into());
        }
        if !is_rexrap_identifier(key) {
            return Some("workflow stable key must be a REXRAP identifier".into());
        }
    }

    let Some(key) = workflow.key.as_deref() else {
        return strict.then(|| "workflow stable key is required".into());
    };
    existing
        .iter()
        .any(|candidate| {
            candidate.id != workflow.id
                && candidate.org_id == workflow.org_id
                && candidate.artifact_key() == key
        })
        .then(|| format!("workflow stable key '{key}' is already in use in this scope"))
}

fn is_rexrap_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

pub async fn validate_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(policy): Extension<Arc<runinator_ws_middleware::RuntimePolicy>>,
    ValidatedJson(workflow): ValidatedJson<WorkflowDefinition>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Some(error) = personal_profile_error(policy.profile(), &workflow) {
        return bad_request(error);
    }
    match authoring.validate(&workflow).await {
        Ok(workflow) => (StatusCode::OK, Json(ApiResponse::Workflow(workflow))),
        Err(err) => validation_error(err.as_ref()),
    }
}

/// dry-run a workflow with the VM's evaluators against live config, publishing no actions.
/// A saved workflow requires `Run`; an unsaved draft only needs an authenticated caller. When
/// `replay_run` is set, that run's recorded outputs drive the walk, so it is gated on the run too.
pub async fn simulate_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    ValidatedJson(request): ValidatedJson<WorkflowSimulateRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Some(id) = request.workflow.id
        && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_workflow(id, Permission::Run)
            .await
    {
        return reply;
    }
    if let Some(run_id) = request.replay_run {
        match authoring.workflow_run(run_id).await {
            Ok(Some(run)) => {
                if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
                    .require_workflow(run.workflow_id, Permission::Run)
                    .await
                {
                    return reply;
                }
            }
            Ok(None) => return not_found(format!("Workflow run {run_id} not found")),
            Err(err) => return api_error(err.to_string()),
        }
    }
    match authoring
        .simulate(&request.workflow, request.inputs, request.replay_run)
        .await
    {
        Ok(run) => match Value::encode(&run) {
            Ok(value) => (StatusCode::OK, Json(ApiResponse::JsonValue(value))),
            Err(err) => api_error(err.to_string()),
        },
        Err(err) => bad_request(err.to_string()),
    }
}

/// list workflow definitions visible to the caller.
#[utoipa::path(
    get,
    path = "/workflows",
    tag = "Workflows",
    responses((status = 200, description = "workflow definitions", body = serde_json::Value)),
)]
pub async fn get_workflows<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Query(query): Query<WorkflowQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Some(name) = query.name {
        return match authoring.fetch_by_name(name).await {
            Ok(Some(workflow)) => match workflow.id {
                Some(id)
                    if AuthzChecker::new(db.as_ref(), &ctx)
                        .require_workflow(id, Permission::View)
                        .await
                        .is_err() =>
                {
                    not_found("Workflow not found")
                }
                _ => (StatusCode::OK, Json(ApiResponse::Workflow(workflow))),
            },
            Ok(None) => not_found("Workflow not found"),
            Err(err) => api_error(err.to_string()),
        };
    }

    match authoring.list().await {
        Ok(workflows) => {
            let visible = AuthzChecker::new(db.as_ref(), &ctx)
                .visible_workflow_ids()
                .await;
            let workflows = match visible {
                Ok(Some(ids)) => workflows
                    .into_iter()
                    .filter(|workflow| workflow.id.is_some_and(|id| ids.contains(&id)))
                    .collect(),
                Ok(None) => workflows,
                Err(reply) => return reply,
            };
            (StatusCode::OK, Json(ApiResponse::WorkflowList(workflows)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn export_workflow_bundle<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
) -> (StatusCode, Json<ApiResponse>) {
    match authoring.export(None).await {
        Ok(mut bundle) => {
            if let Some(ids) = match AuthzChecker::new(db.as_ref(), &ctx)
                .visible_workflow_ids()
                .await
            {
                Ok(ids) => ids,
                Err(reply) => return reply,
            } {
                bundle
                    .workflows
                    .retain(|workflow| workflow.id.is_some_and(|id| ids.contains(&id)));
                bundle
                    .triggers
                    .retain(|trigger| ids.contains(&trigger.workflow_id));
            }
            (StatusCode::OK, Json(ApiResponse::WorkflowBundle(bundle)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn export_single_workflow_bundle<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(workflow_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::View)
        .await
    {
        return reply;
    }
    match authoring.export(Some(workflow_id)).await {
        Ok(bundle) if bundle.workflows.is_empty() => {
            not_found(format!("Workflow {workflow_id} not found"))
        }
        Ok(bundle) => (StatusCode::OK, Json(ApiResponse::WorkflowBundle(bundle))),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn get_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(workflow_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::View)
        .await
    {
        return reply;
    }
    match authoring.fetch(workflow_id).await {
        // a cross-tenant workflow is not-found even if a stray grant would otherwise reveal it.
        Ok(Some(workflow)) => (StatusCode::OK, Json(ApiResponse::Workflow(workflow))),
        Ok(None) => not_found(format!("Workflow {workflow_id} not found")),
        Err(err) => api_error(err.to_string()),
    }
}

/// how many revisions a list returns by default, and the ceiling a caller can ask for. history is
/// small per row but unbounded over time, so the endpoint pages rather than returning everything.
const DEFAULT_REVISION_LIMIT: i64 = 50;
const MAX_REVISION_LIMIT: i64 = 500;

/// list a workflow's revision history, newest first.
#[utoipa::path(
    get,
    path = "/workflows/{id}/revisions",
    tag = "Workflows",
    params(
        ("id" = Uuid, Path, description = "workflow id"),
        ("limit" = Option<i64>, Query, description = "maximum revisions to return (default 50, max 500)"),
    ),
    responses((status = 200, description = "revision history", body = serde_json::Value)),
)]
pub async fn get_workflow_revisions<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(workflow_id): Path<Uuid>,
    Query(query): Query<RevisionListQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::View)
        .await
    {
        return reply;
    }
    let limit = query
        .limit
        .unwrap_or(DEFAULT_REVISION_LIMIT)
        .clamp(1, MAX_REVISION_LIMIT);
    match authoring.revisions(workflow_id, limit).await {
        Ok(revisions) => (
            StatusCode::OK,
            Json(ApiResponse::WorkflowRevisionList(revisions)),
        ),
        Err(err) => api_error(err.to_string()),
    }
}

/// fetch one revision, including the full definition it captured.
#[utoipa::path(
    get,
    path = "/workflows/{id}/revisions/{revision}",
    tag = "Workflows",
    params(
        ("id" = Uuid, Path, description = "workflow id"),
        ("revision" = i64, Path, description = "per-workflow revision number"),
    ),
    responses(
        (status = 200, description = "the revision", body = serde_json::Value),
        (status = 404, description = "no such revision"),
    ),
)]
pub async fn get_workflow_revision<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path((workflow_id, revision)): Path<(Uuid, i64)>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::View)
        .await
    {
        return reply;
    }
    match authoring.revision(workflow_id, revision).await {
        Ok(Some(found)) => (StatusCode::OK, Json(ApiResponse::WorkflowRevision(found))),
        Ok(None) => not_found(format!("Workflow {workflow_id} has no revision {revision}")),
        Err(err) => api_error(err.to_string()),
    }
}

/// restore an earlier revision as the workflow's current definition.
///
/// gated on `Edit` rather than a platform capability: rollback is a write to one workflow, so the
/// resource grant that governs editing it governs this too.
#[utoipa::path(
    post,
    path = "/workflows/{id}/revisions/{revision}/restore",
    tag = "Workflows",
    params(
        ("id" = Uuid, Path, description = "workflow id"),
        ("revision" = i64, Path, description = "revision to restore"),
    ),
    responses(
        (status = 200, description = "the restored definition, saved as a new revision", body = serde_json::Value),
        (status = 404, description = "no such workflow or revision"),
    ),
)]
pub async fn restore_workflow_revision<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + ExecutionProfileStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path((workflow_id, revision)): Path<(Uuid, i64)>,
    Query(options): Query<WorkflowPublishOptions>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::Edit)
        .await
    {
        return reply;
    }
    let mut author = ctx.revision_author();
    if options.contract_override_reason.is_some() {
        if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_workflow(workflow_id, Permission::Own)
            .await
        {
            return reply;
        }
        author.contract_override_reason = options.contract_override_reason;
    }
    match authoring
        .restore_revision(workflow_id, revision, &author)
        .await
    {
        Ok(workflow) => (StatusCode::OK, Json(ApiResponse::Workflow(workflow))),
        Err(err) => publication_error(err),
    }
}

pub async fn duplicate_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + ExecutionProfileStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(workflow_id): Path<Uuid>,
    Query(request): Query<WorkflowDuplicateRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::View)
        .await
    {
        return reply;
    }
    match authoring
        .duplicate(
            workflow_id,
            request.bump,
            &ctx.revision_author(),
            ctx.org_id,
        )
        .await
    {
        Ok(workflow) => {
            if let Some(id) = workflow.id
                && let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx).grant_owner(id).await
            {
                return reply;
            }
            (StatusCode::OK, Json(ApiResponse::Workflow(workflow)))
        }
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn workflow_contract_impact<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(id): Path<Uuid>,
    ValidatedJson(mut proposed): ValidatedJson<WorkflowDefinition>,
) -> Result<
    Json<runinator_models::workflow_contracts::WorkflowContractImpact>,
    (StatusCode, Json<ApiResponse>),
> {
    let checker = AuthzChecker::new(db.as_ref(), &ctx);
    checker.require_workflow(id, Permission::View).await?;
    proposed.id = Some(id);
    let mut impact = authoring
        .contract_impact(&proposed)
        .await
        .map_err(|e| api_error(e.to_string()))?;
    let mut visible = Vec::new();
    for dependent in impact.dependents {
        let kind = if dependent.kind == "workflow" {
            ResourceType::Workflow
        } else {
            ResourceType::Pipeline
        };
        if checker
            .require_resource(kind, dependent.id, Permission::View)
            .await
            .is_ok()
        {
            visible.push(dependent);
        }
    }
    impact.dependents = visible;
    Ok(Json(impact))
}

pub async fn delete_workflow<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
>(
    Extension(db): Extension<Arc<T>>,
    Extension(authoring): Extension<Arc<WorkflowAuthoring<T>>>,
    Extension(ctx): Extension<AuthContext>,
    Path(workflow_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, Permission::Edit)
        .await
    {
        return reply;
    }
    match authoring.delete(workflow_id).await {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => api_error(err.to_string()),
    }
}

/// the `workflows` endpoints.
pub fn routes<
    T: AuthorizationStore
        + DefinitionStore
        + RuntimeStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore
        + ExecutionProfileStore,
>(
    pool: std::sync::Arc<T>,
) -> axum::Router {
    use axum::Extension;
    use axum::routing::{get, post};
    // the adapter host answers what scopes an event can carry, which is what makes an ingress
    // scope checkable at apply time rather than only discoverable by a workflow never starting.
    let host: std::sync::Arc<dyn runinator_adapter_client::AdapterHostClient> =
        std::sync::Arc::new(runinator_adapter_client::HttpAdapterHostClient::from_env());
    axum::Router::new()
        .route(
            runinator_models::api_routes::API_WORKFLOWS,
            get(get_workflows::<T>)
                .post(upsert_workflow::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            runinator_models::api_routes::API_WORKFLOWS_VALIDATE,
            post(validate_workflow::<T>).layer(Extension(pool.clone())),
        )
        .route(
            runinator_models::api_routes::API_WORKFLOWS_SIMULATE,
            post(simulate_workflow::<T>).layer(Extension(pool.clone())),
        )
        .route(
            runinator_models::api_routes::API_WORKFLOWS_EXPORT,
            get(export_workflow_bundle::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}",
            get(get_workflow::<T>)
                .patch(upsert_workflow::<T>)
                .delete(delete_workflow::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/export",
            get(export_single_workflow_bundle::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/duplicate",
            post(duplicate_workflow::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/revisions",
            get(get_workflow_revisions::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/contract-impact",
            post(workflow_contract_impact::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/revisions/{revision}",
            get(get_workflow_revision::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/revisions/{revision}/restore",
            post(restore_workflow_revision::<T>).layer(Extension(pool.clone())),
        )
        // applied last so it wraps every route above it.
        .layer(Extension(host))
}

/// the openapi entries for the routes above.
pub const DOCS: &[EndpointDoc] = &[
    endpoint!(
        "post",
        "/workflows/{id}/contract-impact",
        "Workflows",
        "Preview contract compatibility",
        "Read-only input/output compatibility, required major bump, and visible direct consumers. Pinned consumers keep their revision.",
        false,
        json_body("Proposed definition", Example::Workflow),
        &[],
        200,
        "contract impact",
        Example::None,
    ),
    endpoint!(
        "get",
        "/workflows",
        "Workflows",
        "List workflow definitions",
        "Lists workflow definitions visible to the caller. Supplying `name` returns the matching workflow instead of the full list.",
        false,
        None,
        WORKFLOW_FILTERS,
        200,
        "workflow definitions",
        Example::WorkflowList,
    ),
    endpoint!(
        "post",
        "/workflows",
        "Workflows",
        "Create or replace a workflow",
        "Stores a workflow definition. New workflows are owned by the creator; updating an existing workflow requires edit access.",
        false,
        json_body(
            "Workflow definition to create or replace.",
            Example::Workflow,
        ),
        &[],
        200,
        "stored workflow definition",
        Example::Workflow,
    ),
    endpoint!(
        "post",
        "/workflows/validate",
        "Workflows",
        "Validate a workflow definition",
        "Validates a workflow against graph, typing, provider, and config rules without saving it.",
        false,
        json_body("Workflow definition to validate.", Example::Workflow),
        &[],
        200,
        "validated workflow definition",
        Example::Workflow,
    ),
    endpoint!(
        "get",
        "/workflows/export",
        "Packs",
        "Export visible workflows",
        "Exports the caller's visible workflow definitions and triggers as a JSON workflow bundle.",
        false,
        None,
        &[],
        200,
        "workflow bundle",
        Example::WorkflowBundle,
    ),
    endpoint!(
        "get",
        "/workflows/{id}",
        "Workflows",
        "Get a workflow",
        "Fetches one workflow definition by id if the caller has view access.",
        false,
        None,
        &[],
        200,
        "workflow definition",
        Example::Workflow,
    ),
    endpoint!(
        "patch",
        "/workflows/{id}",
        "Workflows",
        "Update a workflow",
        "Replaces the stored workflow definition for the id in the path. The request body should carry the full workflow definition.",
        false,
        json_body("Workflow definition to store.", Example::Workflow),
        &[],
        200,
        "updated workflow definition",
        Example::Workflow,
    ),
    endpoint!(
        "delete",
        "/workflows/{id}",
        "Workflows",
        "Delete a workflow",
        "Deletes a workflow definition. The caller must have edit access.",
        false,
        None,
        &[],
        200,
        "workflow deleted",
        Example::TaskResponse,
    ),
    endpoint!(
        "get",
        "/workflows/{id}/export",
        "Packs",
        "Export one workflow",
        "Exports one workflow definition and its triggers as a JSON workflow bundle.",
        false,
        None,
        &[],
        200,
        "workflow bundle",
        Example::WorkflowBundle,
    ),
    endpoint!(
        "post",
        "/workflows/{id}/duplicate",
        "Workflows",
        "Duplicate a workflow",
        "Creates a copy of a workflow. The optional `bump` query in the model controls version bump behavior.",
        false,
        None,
        &[],
        200,
        "duplicated workflow",
        Example::Workflow,
    ),
];

mod workflow_publish_options;
pub use workflow_publish_options::WorkflowPublishOptions;

mod workflow_query;
pub use workflow_query::WorkflowQuery;

mod revision_list_query;
pub use revision_list_query::RevisionListQuery;
