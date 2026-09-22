use std::{net::SocketAddr, sync::Arc};
use uuid::Uuid;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, Path, Query},
    http::{HeaderMap, StatusCode},
};
use runinator_models::{
    orchestration::IngressTargetKind,
    replicas::{TriggerActorType, TriggerSourceKind, WorkflowRunProvenance},
    runs::RunPage,
};
use runinator_store::{
    EngineStore,
    roles::{
        AiUsageStore, FileStore, IngressStore, OrchestrationStore, RunStore, ScheduleStore,
        WorkflowVmStore,
    },
};

use runinator_engine::services::{
    CreateWorkflowRunRequest, IngressOperations, OrchestrationOperations, OutOfBandOverrideRequest,
    RunOperations,
};
use runinator_ws_core::ValidatedJson;
use runinator_ws_core::models::{
    self, ApiError, ApiResponse, IngressAdmissionQuery, IngressEventRequest, IngressResponse,
    ManagedRunOverrideRequest, RunPageQuery, SchedulerRunClaimReleaseRequest,
    SchedulerRunClaimRenewRequest, SchedulerRunClaimRequest, TaskResponseSchema,
    WorkflowRunRequest, WorkflowRunStatusQuery, WorkflowRunStatusRequest,
    WorkflowTriggerRunRequest,
};
use runinator_ws_core::openapi::docs::{
    EndpointDoc, EndpointPolicy, Example, ParamDoc, WORKFLOW_RUN_FILTERS, endpoint,
    endpoint_with_policy, json_body,
};
use runinator_ws_core::responses::{api_error, bad_request, not_found};
use runinator_ws_middleware::authz::{AuthContextExt, IntoReply};
use runinator_ws_middleware::authz::{AuthorizationStore, AuthzChecker};

/// Persistence the workflow-run HTTP surface coordinates. It excludes authoring, settings,
/// notifications, functions, and replica management while keeping the cross-domain run commands
/// atomic at the handler boundary.

pub async fn get_run_ai_usage<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::View)
        .await
    {
        return reply.into_reply();
    }
    match operations.ai_usage_for_run(workflow_run_id).await {
        Ok(report) => (StatusCode::OK, Json(ApiResponse::AiUsageReport(report))),
        Err(error) => api_error(error.to_string()),
    }
}

pub async fn get_workflow_ai_usage<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_id): Path<Uuid>,
    Query(query): Query<AiUsageQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_resource(
            runinator_models::auth::ResourceType::Workflow,
            workflow_id,
            runinator_models::auth::Permission::View,
        )
        .await
    {
        return reply.into_reply();
    }
    match operations
        .ai_usage_for_workflow(workflow_id, query.since, query.until)
        .await
    {
        Ok(report) => (StatusCode::OK, Json(ApiResponse::AiUsageReport(report))),
        Err(error) => api_error(error.to_string()),
    }
}

pub async fn create_workflow_trigger_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    _headers: HeaderMap,
    _connect: ConnectInfo<SocketAddr>,
    Path(trigger_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<WorkflowTriggerRunRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_trigger_workflow(trigger_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    match operations
        .create_for_trigger(
            trigger_id,
            request.parameters,
            request.debug,
            None,
            Some(request_actor_display_name()),
        )
        .await
    {
        Ok(run) => (
            StatusCode::ACCEPTED,
            Json(ApiResponse::WorkflowRun(Box::new(
                models::WorkflowRunResponse::new(run),
            ))),
        ),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn create_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    headers: HeaderMap,
    ConnectInfo(connect): ConnectInfo<SocketAddr>,
    Path(workflow_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<WorkflowRunRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    match operations
        .create(CreateWorkflowRunRequest {
            workflow_id,
            parameters: request.parameters,
            debug: request.debug,
            name: request.name,
            provenance: request_provenance(
                TriggerSourceKind::Api,
                &headers,
                connect,
                runinator_models::json!({}),
            ),
            file_ids: request.file_ids,
            org_id: ctx.org_id,
            principal_id: ctx.principal_id,
        })
        .await
    {
        Ok(run) => (
            StatusCode::ACCEPTED,
            Json(ApiResponse::WorkflowRun(Box::new(
                models::WorkflowRunResponse::new(run),
            ))),
        ),
        Err(err) => api_error(err.to_string()),
    }
}

/// Admit an opaque ingress event before creating a workflow run. The durable admission is shared
/// with pipeline ingress, so targets that intentionally name the same scope exclude one another.
pub async fn ingress_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    headers: HeaderMap,
    ConnectInfo(connect): ConnectInfo<SocketAddr>,
    Path(workflow_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<IngressEventRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_workflow(workflow_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let provenance = request_provenance(
        TriggerSourceKind::Api,
        &headers,
        connect,
        runinator_models::json!({
            "ingress_source": request.source.clone(),
            "ingress_event_id": request.event_id.clone(),
        }),
    );
    process_workflow_ingress(WorkflowIngressContext {
        db,
        operations,
        caller_org_id: ctx.org_id,
        actor_id: ctx.principal_id,
        workflow_id,
        request,
        provenance,
        bypass_gate: false,
    })
    .await
}

pub(crate) async fn process_workflow_ingress<T: RunOperationsStore>(
    context: WorkflowIngressContext<T>,
) -> (StatusCode, Json<ApiResponse>) {
    use runinator_engine::services::{PipelineIngressError, PipelineIngressRequest};
    let request = context.request;
    match runinator_engine::services::process_workflow_ingress(
        runinator_engine::services::WorkflowIngressContext {
            db: context.db,
            operations: context.operations,
            caller_org_id: context.caller_org_id,
            actor_id: context.actor_id,
            workflow_id: context.workflow_id,
            provenance: context.provenance,
            bypass_gate: context.bypass_gate,
            request: PipelineIngressRequest {
                source: request.source,
                event_id: request.event_id,
                event_type: request.event_type,
                correlation_key: request.correlation_key,
                payload: request.payload,
                provenance: request.provenance,
                occurred_at: request.occurred_at,
            },
        },
    )
    .await
    {
        Ok(value) => (
            StatusCode::ACCEPTED,
            Json(ApiResponse::Ingress(IngressResponse {
                admission_id: value.admission_id,
                generation: value.generation,
                disposition: value.disposition,
                duplicate: value.duplicate,
                queue_position: value.queue_position,
                workflow_run_id: value.workflow_run_id,
                pipeline_run_id: value.pipeline_run_id,
                orchestration_binding_id: value.orchestration_binding_id,
                message: value.message,
            })),
        ),
        Err(PipelineIngressError::Held(record)) => (
            StatusCode::ACCEPTED,
            Json(ApiResponse::ExternalIngressRecord(*record)),
        ),
        Err(PipelineIngressError::Full) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiResponse::ApiError(ApiError::new(
                "ingress review queue is full; retry later",
            ))),
        ),
        Err(PipelineIngressError::NotFound(message)) => not_found(message),
        Err(PipelineIngressError::Invalid(message)) => bad_request(message),
        Err(PipelineIngressError::Internal(message)) => api_error(message),
        Err(PipelineIngressError::Conflict(message)) => conflict(message),
    }
}
fn conflict(message: impl Into<String>) -> (StatusCode, Json<ApiResponse>) {
    (
        StatusCode::CONFLICT,
        Json(ApiResponse::ApiError(ApiError::new(message))),
    )
}

pub async fn get_ingress_admission<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Query(query): Query<IngressAdmissionQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    let ingress = IngressOperations::new(db.clone());
    let admission = match ingress
        .fetch(ctx.org_id, query.scope, query.correlation_key)
        .await
    {
        Ok(Some(value)) => value,
        Ok(None) => return not_found("ingress admission not found"),
        Err(err) => return api_error(err.to_string()),
    };
    let checker = AuthzChecker::new(db.as_ref(), &ctx);
    let authorized = match admission.target.kind {
        IngressTargetKind::Workflow => {
            checker
                .require_workflow(
                    admission.target.id,
                    runinator_models::auth::Permission::View,
                )
                .await
        }
        IngressTargetKind::Pipeline => {
            checker
                .require_pipeline(
                    admission.target.id,
                    runinator_models::auth::Permission::View,
                )
                .await
        }
    };
    if let Err(reply) = authorized {
        return reply.into_reply();
    }
    (
        StatusCode::OK,
        Json(ApiResponse::IngressAdmission(admission)),
    )
}

pub async fn get_ingress_timeline<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Query(query): Query<IngressAdmissionQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    let ingress = IngressOperations::new(db.clone());
    let admission = match ingress
        .fetch(ctx.org_id, query.scope, query.correlation_key)
        .await
    {
        Ok(Some(value)) => value,
        Ok(None) => return not_found("ingress admission not found"),
        Err(err) => return api_error(err.to_string()),
    };
    let checker = AuthzChecker::new(db.as_ref(), &ctx);
    let authorized = match admission.target.kind {
        IngressTargetKind::Workflow => {
            checker
                .require_workflow(
                    admission.target.id,
                    runinator_models::auth::Permission::View,
                )
                .await
        }
        IngressTargetKind::Pipeline => {
            checker
                .require_pipeline(
                    admission.target.id,
                    runinator_models::auth::Permission::View,
                )
                .await
        }
    };
    if let Err(reply) = authorized {
        return reply.into_reply();
    }
    match ingress
        .timeline(admission.id.expect("stored admission id"))
        .await
    {
        Ok(events) => (StatusCode::OK, Json(ApiResponse::IngressTimeline(events))),
        Err(err) => api_error(err.to_string()),
    }
}

fn request_provenance(
    source_kind: TriggerSourceKind,
    headers: &HeaderMap,
    connect: SocketAddr,
    metadata: runinator_models::value::Value,
) -> WorkflowRunProvenance {
    WorkflowRunProvenance {
        source_kind: Some(source_kind),
        actor_type: Some(TriggerActorType::User),
        actor_replica_id: None,
        actor_display_name: Some(request_actor_display_name()),
        request_host: headers
            .get("host")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string),
        request_ip: headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| Some(connect.ip().to_string())),
        metadata,
    }
}

fn request_actor_display_name() -> String {
    "api".into()
}

pub async fn claim_workflow_runs_for_scheduler<T: RunOperationsStore>(
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    ValidatedJson(request): ValidatedJson<SchedulerRunClaimRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_system_role(&[
        runinator_models::rbac::SystemRole::Engine,
        runinator_models::rbac::SystemRole::Worker,
        runinator_models::rbac::SystemRole::Agent,
    ]) {
        return reply.into_reply();
    }
    let statuses = if request.statuses.is_empty() {
        vec![
            runinator_models::workflows::WorkflowStatus::Queued,
            runinator_models::workflows::WorkflowStatus::Running,
            runinator_models::workflows::WorkflowStatus::DebugPaused,
            runinator_models::workflows::WorkflowStatus::Waiting,
            runinator_models::workflows::WorkflowStatus::Parked,
            runinator_models::workflows::WorkflowStatus::Sleeping,
            runinator_models::workflows::WorkflowStatus::ApprovalRequired,
            runinator_models::workflows::WorkflowStatus::InputRequired,
            runinator_models::workflows::WorkflowStatus::Blocked,
        ]
    } else {
        request.statuses
    };
    match operations
        .claim_for_scheduler(
            request.scheduler_id,
            statuses,
            request.lease_until,
            request.limit.unwrap_or(50),
        )
        .await
    {
        Ok(runs) => (StatusCode::OK, Json(ApiResponse::WorkflowRunList(runs))),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn renew_workflow_run_claim<T: RunOperationsStore>(
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<SchedulerRunClaimRenewRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_system_role(&[
        runinator_models::rbac::SystemRole::Engine,
        runinator_models::rbac::SystemRole::Worker,
        runinator_models::rbac::SystemRole::Agent,
    ]) {
        return reply.into_reply();
    }
    match operations
        .renew_scheduler_claim(workflow_run_id, request.scheduler_id, request.lease_until)
        .await
    {
        Ok(true) => (
            StatusCode::OK,
            Json(ApiResponse::TaskResponse(
                runinator_models::web::TaskResponse {
                    success: true,
                    message: "Workflow run claim renewed".into(),
                },
            )),
        ),
        Ok(false) => not_found(format!("Workflow run claim {workflow_run_id} not held")),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn release_workflow_run_claim<T: RunOperationsStore>(
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<SchedulerRunClaimReleaseRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_system_role(&[
        runinator_models::rbac::SystemRole::Engine,
        runinator_models::rbac::SystemRole::Worker,
        runinator_models::rbac::SystemRole::Agent,
    ]) {
        return reply.into_reply();
    }
    match operations
        .release_scheduler_claim(workflow_run_id, request.scheduler_id)
        .await
    {
        Ok(()) => (
            StatusCode::OK,
            Json(ApiResponse::TaskResponse(
                runinator_models::web::TaskResponse {
                    success: true,
                    message: "Workflow run claim released".into(),
                },
            )),
        ),
        Err(err) => api_error(err.to_string()),
    }
}

#[utoipa::path(
    post,
    path = "/workflow_runs/{id}/cancel",
    tag = "Workflow Runs",
    params(("id" = Uuid, Path, description = "Workflow run identifier.")),
    request_body = Option<runinator_ws_core::models::ManagedRunOverrideRequest>,
    responses(
        (status = 200, description = "workflow run cancel requested", body = TaskResponseSchema),
        (status = 400, description = "workflow run could not be canceled", body = runinator_ws_core::models::ApiError),
        (status = 401, description = "request is missing or has an invalid credential", body = runinator_ws_core::models::ApiError),
    ),
)]
pub async fn cancel_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    body: Option<ValidatedJson<ManagedRunOverrideRequest>>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let override_request = body.as_ref().map(|ValidatedJson(request)| request);
    if let Err(reply) = authorize_workflow_run_control(
        db.clone(),
        operations.as_ref(),
        &ctx,
        workflow_run_id,
        "cancel",
        override_request,
    )
    .await
    {
        return reply.into_reply();
    }
    match operations.cancel(workflow_run_id).await {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => bad_request(err.to_string()),
    }
}

#[utoipa::path(
    post,
    path = "/workflow_runs/{id}/pause",
    tag = "Workflow Runs",
    params(("id" = Uuid, Path, description = "Workflow run identifier.")),
    request_body = Option<runinator_ws_core::models::ManagedRunOverrideRequest>,
    responses(
        (status = 200, description = "workflow run pause requested", body = TaskResponseSchema),
        (status = 400, description = "workflow run could not be paused", body = runinator_ws_core::models::ApiError),
        (status = 401, description = "request is missing or has an invalid credential", body = runinator_ws_core::models::ApiError),
    ),
)]
pub async fn pause_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    body: Option<ValidatedJson<ManagedRunOverrideRequest>>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let override_request = body.as_ref().map(|ValidatedJson(request)| request);
    if let Err(reply) = authorize_workflow_run_control(
        db.clone(),
        operations.as_ref(),
        &ctx,
        workflow_run_id,
        "pause",
        override_request,
    )
    .await
    {
        return reply.into_reply();
    }
    match operations.pause(workflow_run_id).await {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => bad_request(err.to_string()),
    }
}

#[utoipa::path(
    post,
    path = "/workflow_runs/{id}/resume",
    tag = "Workflow Runs",
    params(("id" = Uuid, Path, description = "Workflow run identifier.")),
    request_body = Option<runinator_ws_core::models::ManagedRunOverrideRequest>,
    responses(
        (status = 200, description = "workflow run resume requested", body = TaskResponseSchema),
        (status = 400, description = "workflow run could not be resumed", body = runinator_ws_core::models::ApiError),
        (status = 401, description = "request is missing or has an invalid credential", body = runinator_ws_core::models::ApiError),
    ),
)]
pub async fn resume_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    body: Option<ValidatedJson<ManagedRunOverrideRequest>>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let override_request = body.as_ref().map(|ValidatedJson(request)| request);
    if let Err(reply) = authorize_workflow_run_control(
        db.clone(),
        operations.as_ref(),
        &ctx,
        workflow_run_id,
        "resume",
        override_request,
    )
    .await
    {
        return reply.into_reply();
    }
    match operations.resume(workflow_run_id).await {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => bad_request(err.to_string()),
    }
}

#[utoipa::path(
    post,
    path = "/workflow_runs/{id}/replay",
    tag = "Workflow Runs",
    params(("id" = Uuid, Path, description = "Workflow run identifier.")),
    request_body = Option<runinator_ws_core::models::WorkflowRunReplayRequest>,
    responses(
        (status = 202, description = "workflow run replay accepted", body = serde_json::Value),
        (status = 400, description = "workflow run could not be replayed", body = runinator_ws_core::models::ApiError),
        (status = 401, description = "request is missing or has an invalid credential", body = runinator_ws_core::models::ApiError),
    ),
)]
pub async fn replay_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    body: Option<ValidatedJson<runinator_ws_core::models::WorkflowRunReplayRequest>>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let request = body
        .map(|ValidatedJson(request)| request)
        .unwrap_or_default();
    let replay_options = runinator_models::replay::ReplayOptions {
        from_step_id: request.from_step_id.clone(),
        plan_fingerprint: request.plan_fingerprint.clone(),
        acknowledge_review: request.acknowledge_review,
    };
    if let Err(error) = operations
        .validate_replay(workflow_run_id, &replay_options)
        .await
    {
        return bad_request(error.to_string());
    }
    let override_request = ManagedRunOverrideRequest {
        reason: request.override_reason.clone(),
        idempotency_key: request.idempotency_key.clone(),
    };
    if let Err(reply) = authorize_workflow_run_control(
        db.clone(),
        operations.as_ref(),
        &ctx,
        workflow_run_id,
        "replay",
        Some(&override_request),
    )
    .await
    {
        return reply.into_reply();
    }
    match operations
        .replay_reviewed(workflow_run_id, replay_options)
        .await
    {
        Ok(run) => (
            StatusCode::ACCEPTED,
            Json(ApiResponse::WorkflowRun(Box::new(
                models::WorkflowRunResponse::new(run),
            ))),
        ),
        Err(err) => bad_request(err.to_string()),
    }
}
async fn require_unmanaged_workflow_run<T: RunOperationsStore>(
    operations: &RunOperations<T>,
    workflow_run_id: Uuid,
) -> Result<(), (StatusCode, Json<ApiResponse>)> {
    match operations
        .managed_orchestration_binding(workflow_run_id)
        .await
    {
        Ok(Some(_)) => Err(bad_request(
            "This workflow run belongs to a correlated orchestration; send a named intent to the orchestration instead",
        )),
        Ok(None) => Ok(()),
        Err(error) => Err(api_error(error.to_string())),
    }
}

pub async fn get_replay_plan<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(id): Path<Uuid>,
    Query(query): Query<ReplayPlanQuery>,
) -> Result<Json<runinator_models::replay::ReplayPlan>, (StatusCode, Json<ApiResponse>)> {
    AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(id, runinator_models::auth::Permission::Run)
        .await
        .map_err(|reply| reply.into_reply())?;
    operations
        .replay_plan(id, query.from_step_id)
        .await
        .map(Json)
        .map_err(|error| bad_request(error.to_string()))
}
async fn authorize_workflow_run_control<T: RunOperationsStore>(
    db: Arc<T>,
    operations: &RunOperations<T>,
    ctx: &runinator_models::auth::AuthContext,
    workflow_run_id: Uuid,
    action: &str,
    request: Option<&ManagedRunOverrideRequest>,
) -> Result<(), (StatusCode, Json<ApiResponse>)> {
    let Some(binding) = operations
        .managed_orchestration_binding(workflow_run_id)
        .await
        .map_err(|error| api_error(error.to_string()))?
    else {
        return Ok(());
    };
    if !ctx.is_platform_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ApiResponse::ApiError(ApiError::new(
                "Only a platform administrator may force a managed workflow run control",
            ))),
        ));
    }
    let reason = request
        .and_then(|request| request.reason.as_deref())
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .ok_or_else(|| bad_request("A force override requires a non-empty reason"))?;
    let idempotency_key = request
        .and_then(|request| request.idempotency_key.as_deref())
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .ok_or_else(|| bad_request("A force override requires an idempotency key"))?;
    let record = OrchestrationOperations::new(db)
        .record_out_of_band_override(
            &binding,
            OutOfBandOverrideRequest {
                target_kind: "workflow_run".into(),
                target_id: workflow_run_id,
                action: action.into(),
                reason: reason.to_owned(),
                idempotency_key: idempotency_key.to_owned(),
                actor_id: ctx.principal_id,
            },
        )
        .await
        .map_err(|error| api_error(error.to_string()))?;
    if record.duplicate {
        return Err((
            StatusCode::CONFLICT,
            Json(ApiResponse::ApiError(ApiError::new(
                "This force override idempotency key was already used",
            ))),
        ));
    }
    Ok(())
}

/// deliver an event to a parked `event_source` node in one run. the node consumes it on the next
/// drive and re-parks, so repeated deliveries drive repeated iterations of its body.
pub async fn deliver_run_event<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path((workflow_run_id, node_id)): Path<(Uuid, String)>,
    ValidatedJson(request): ValidatedJson<runinator_ws_core::models::EventDeliveryRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    // the VM matches on the event's `type` and evaluates the node's filter against the whole
    // object, so the declared type rides alongside the payload rather than replacing it.
    let mut event = request.data;
    if let (Some(event_type), Some(object)) = (request.event_type, event.as_object_mut()) {
        object.insert("type".into(), event_type.into());
    }
    match operations
        .deliver_event(workflow_run_id, node_id, event)
        .await
    {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::TaskResponse(response))),
        Err(err) => bad_request(err.to_string()),
    }
}

pub async fn deliver_signal<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<runinator_ws_core::models::SignalDeliveryRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    match operations
        .deliver_signal(workflow_run_id, request.name, request.payload)
        .await
    {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::TaskResponse(response))),
        Err(err) => bad_request(err.to_string()),
    }
}

/// ask a run to raise an interrupt, running the handler region declared for that source.
///
/// nothing about serviceability is decided here — the request is recorded on the thread and the VM
/// raises or drops it on the next drive of the target thread. that keeps one copy of the fail-open
/// rules, in the crate that owns them.
pub async fn request_interrupt<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<runinator_ws_core::models::InterruptRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Run)
        .await
    {
        return reply.into_reply();
    }
    let raw = request.source.as_deref().unwrap_or("external");
    let Ok(source) = raw.parse::<runinator_models::interrupt::InterruptSource>() else {
        return bad_request(format!("Unknown interrupt source '{raw}'"));
    };
    // only a requested source can be asked for out of band. a drive-matched source (wake, timeout,
    // failure, resolved, child) is classified by the VM from the effect that just settled, so a
    // request for one would sit on the continuation unconsumed and shadow a later genuine request.
    if !source.requested() {
        return bad_request(format!(
            "Interrupt source '{raw}' cannot be requested; it is only raised by a matching drive"
        ));
    }
    match operations
        .request_interrupt(
            workflow_run_id,
            source,
            request.payload,
            request.continuation_id,
        )
        .await
    {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::TaskResponse(response))),
        Err(err) => bad_request(err.to_string()),
    }
}

#[utoipa::path(
    post,
    path = "/workflow_runs/{id}/rename",
    tag = "Workflow Runs",
    params(("id" = Uuid, Path, description = "Workflow run identifier.")),
    request_body = runinator_ws_core::models::WorkflowRunRenameRequest,
    responses(
        (status = 200, description = "workflow run renamed", body = TaskResponseSchema),
        (status = 400, description = "workflow run could not be renamed", body = runinator_ws_core::models::ApiError),
        (status = 401, description = "request is missing or has an invalid credential", body = runinator_ws_core::models::ApiError),
    ),
)]
pub async fn rename_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<runinator_ws_core::models::WorkflowRunRenameRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Edit)
        .await
    {
        return reply.into_reply();
    }
    match operations.rename(workflow_run_id, request.name).await {
        Ok(response) => (StatusCode::OK, Json(ApiResponse::TaskResponse(response))),
        Err(err) => bad_request(err.to_string()),
    }
}

/// list workflow runs, optionally filtered by status.
#[utoipa::path(
    get,
    path = "/workflow_runs",
    tag = "Workflow Runs",
    responses((status = 200, description = "workflow runs", body = serde_json::Value)),
)]
pub async fn get_workflow_runs<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Query(query): Query<WorkflowRunStatusQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    let visible = match AuthzChecker::new(db.as_ref(), &ctx)
        .visible_workflow_ids()
        .await
    {
        Ok(visible) => visible,
        Err(reply) => return reply.into_reply(),
    };

    if let Some(name) = query.name {
        return match operations
            .list_workflow_by_name(name, query.open.unwrap_or(false))
            .await
        {
            Ok(runs) => (
                StatusCode::OK,
                Json(ApiResponse::WorkflowRunList(filter_runs(runs, &visible))),
            ),
            Err(err) => api_error(err.to_string()),
        };
    }

    if let Some(workflow_id) = query.workflow_id {
        if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
            .require_workflow(workflow_id, runinator_models::auth::Permission::View)
            .await
        {
            return reply.into_reply();
        }
        return match operations.list_workflow_for_definition(workflow_id).await {
            Ok(runs) => (StatusCode::OK, Json(ApiResponse::WorkflowRunList(runs))),
            Err(err) => api_error(err.to_string()),
        };
    }

    if let Some(status) = query.status {
        return match operations.list_workflow_by_status(status).await {
            Ok(runs) => (
                StatusCode::OK,
                Json(ApiResponse::WorkflowRunList(filter_runs(runs, &visible))),
            ),
            Err(err) => api_error(err.to_string()),
        };
    }

    let limit = query
        .limit
        .map(|value| value.clamp(1, MAX_RECENT_RUN_LIMIT))
        .unwrap_or(DEFAULT_RECENT_RUN_LIMIT);
    match operations.list_recent_workflow(limit).await {
        Ok(runs) => (
            StatusCode::OK,
            Json(ApiResponse::WorkflowRunList(filter_runs(runs, &visible))),
        ),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn get_workflow_runs_page<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Query(query): Query<RunPageQuery>,
) -> (StatusCode, Json<ApiResponse>) {
    let search = match query.search::<runinator_models::workflows::WorkflowRun>() {
        Ok(search) => search,
        Err(error) => return bad_request(error),
    };
    let visible = match AuthzChecker::new(db.as_ref(), &ctx)
        .visible_workflow_ids()
        .await
    {
        Ok(visible) => visible,
        Err(reply) => return reply.into_reply(),
    };
    match operations.search_workflow(search.clone()).await {
        Ok(rows) => {
            let mut page = RunPage::from_rows(rows, (search.limit - 1) as usize, |run| {
                format!("{}:{}", run.created_at.timestamp(), run.id)
            });
            page.items = filter_runs(page.items, &visible);
            (StatusCode::OK, Json(ApiResponse::WorkflowRunPage(page)))
        }
        Err(error) => api_error(error.to_string()),
    }
}

/// default cap on the unfiltered recent-runs list, so a long-lived deployment's history doesn't grow
/// the dashboard's poll payload without bound. clients can request more via `?limit=` up to the max.
const DEFAULT_RECENT_RUN_LIMIT: i64 = 200;

/// hard ceiling on `?limit=`, so a client can't ask for an unbounded dump.
const MAX_RECENT_RUN_LIMIT: i64 = 1000;

pub async fn update_workflow_run<T: RunOperationsStore>(
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
    ValidatedJson(request): ValidatedJson<WorkflowRunStatusRequest>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = ctx.require_system_role(&[
        runinator_models::rbac::SystemRole::Engine,
        runinator_models::rbac::SystemRole::Worker,
        runinator_models::rbac::SystemRole::Agent,
    ]) {
        return reply.into_reply();
    }
    match operations
        .update_workflow_status(workflow_run_id, request.status, request.message)
        .await
    {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn get_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::View)
        .await
    {
        return reply.into_reply();
    }
    match operations.fetch_workflow(workflow_run_id).await {
        Ok(Some(run)) => match super::workflow_vm::load_run_detail(db.as_ref(), run).await {
            Ok(detail) => (
                StatusCode::OK,
                Json(ApiResponse::WorkflowRun(Box::new(detail))),
            ),
            Err(err) => api_error(err.to_string()),
        },
        Ok(None) => not_found(format!("Workflow run {workflow_run_id} not found")),
        Err(err) => api_error(err.to_string()),
    }
}

pub async fn delete_workflow_run<T: RunOperationsStore>(
    Extension(db): Extension<Arc<T>>,
    Extension(operations): Extension<Arc<RunOperations<T>>>,
    Extension(ctx): Extension<runinator_models::auth::AuthContext>,
    Path(workflow_run_id): Path<Uuid>,
) -> (StatusCode, Json<ApiResponse>) {
    if let Err(reply) = AuthzChecker::new(db.as_ref(), &ctx)
        .require_run_workflow(workflow_run_id, runinator_models::auth::Permission::Edit)
        .await
    {
        return reply.into_reply();
    }
    if let Err(reply) = require_unmanaged_workflow_run(operations.as_ref(), workflow_run_id).await {
        return reply.into_reply();
    }
    match operations.delete(workflow_run_id).await {
        Ok(resp) => (StatusCode::OK, Json(ApiResponse::TaskResponse(resp))),
        Err(err) => api_error(err.to_string()),
    }
}

pub fn compute_stale_seconds(updated_at: &str) -> Option<i64> {
    let parsed = chrono::DateTime::parse_from_rfc3339(updated_at).ok()?;
    let now = chrono::Utc::now();
    Some((now - parsed.with_timezone(&chrono::Utc)).num_seconds())
}

fn filter_runs(
    runs: Vec<runinator_models::workflows::WorkflowRun>,
    visible: &Option<std::collections::HashSet<Uuid>>,
) -> Vec<runinator_models::workflows::WorkflowRun> {
    match visible {
        Some(ids) => runs
            .into_iter()
            .filter(|run| ids.contains(&run.workflow_id))
            .collect(),
        None => runs,
    }
}

/// the `runs` endpoints.
pub fn routes<T: RunOperationsStore>(pool: std::sync::Arc<T>) -> axum::Router {
    use axum::Extension;
    use axum::routing::{get, post};
    axum::Router::new()
        .route(
            "/workflow_triggers/{id}/runs",
            post(create_workflow_trigger_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            runinator_models::api_routes::API_WORKFLOW_RUNS,
            get(get_workflow_runs::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/page",
            get(get_workflow_runs_page::<T>).layer(Extension(pool.clone())),
        )
        .route(
            runinator_models::api_routes::API_SCHEDULER_WORKFLOW_RUNS_CLAIM,
            post(claim_workflow_runs_for_scheduler::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/runs",
            post(create_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/ingress",
            post(ingress_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/ingress/admission",
            get(get_ingress_admission::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/ingress/admission/events",
            get(get_ingress_timeline::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}",
            get(get_workflow_run::<T>)
                .patch(update_workflow_run::<T>)
                .delete(delete_workflow_run::<T>)
                .layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/ai-usage",
            get(get_run_ai_usage::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflows/{id}/ai-usage",
            get(get_workflow_ai_usage::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/scheduler/workflow_runs/{id}/claim/renew",
            post(renew_workflow_run_claim::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/scheduler/workflow_runs/{id}/claim/release",
            post(release_workflow_run_claim::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/cancel",
            post(cancel_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/pause",
            post(pause_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/resume",
            post(resume_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/signals",
            post(deliver_signal::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/interrupts",
            post(request_interrupt::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/events/{node_id}",
            post(deliver_run_event::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/replay",
            post(replay_workflow_run::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/replay-plan",
            get(get_replay_plan::<T>).layer(Extension(pool.clone())),
        )
        .route(
            "/workflow_runs/{id}/rename",
            post(rename_workflow_run::<T>).layer(Extension(pool.clone())),
        )
}

/// the openapi entries for the routes above.
const AI_USAGE_TIME_BOUNDS: &[ParamDoc] = &[
    ParamDoc {
        name: "since",
        location: "query",
        description: "Include usage recorded at or after this RFC 3339 timestamp.",
        required: false,
        example: "2026-09-01T00:00:00Z",
    },
    ParamDoc {
        name: "until",
        location: "query",
        description: "Include usage recorded at or before this RFC 3339 timestamp.",
        required: false,
        example: "2026-09-30T23:59:59Z",
    },
];

pub const DOCS: &[EndpointDoc] = &[
    endpoint!(
        "get",
        "/workflow_runs/{id}/ai-usage",
        "Workflow runs",
        "Get run AI usage",
        "Returns durable token and immutable cost accounting for one workflow run.",
        false,
        None,
        &[],
        200,
        "AI usage report",
        Example::None,
    ),
    endpoint!(
        "get",
        "/workflows/{id}/ai-usage",
        "Workflows",
        "Get workflow AI usage",
        "Returns retained AI usage grouped by run, node, provider, and model. Optional since/until timestamps bound the report.",
        false,
        None,
        AI_USAGE_TIME_BOUNDS,
        200,
        "AI usage report",
        Example::None,
    ),
    endpoint!(
        "get",
        "/workflow_runs/{id}/replay-plan",
        "Workflow runs",
        "Preview replay safety",
        "Read-only replay plan from the frozen module and durable receipts. Use from_step_id to select a restart; review requires acknowledgement bound to the returned fingerprint.",
        false,
        None,
        &[],
        200,
        "replay plan",
        Example::None,
    ),
    endpoint!(
        "post",
        "/workflow_triggers/{id}/runs",
        "Workflow Runs",
        "Start a run from a trigger",
        "Creates a workflow run using a trigger id and the supplied parameters.",
        false,
        json_body("Trigger run parameters.", Example::WorkflowRunRequest),
        &[],
        202,
        "workflow run accepted",
        Example::WorkflowRun,
    ),
    endpoint!(
        "get",
        "/workflow_runs",
        "Workflow Runs",
        "List workflow runs",
        "Lists recent workflow runs visible to the caller, with optional filters by status, workflow id, name, or open state.",
        false,
        None,
        WORKFLOW_RUN_FILTERS,
        200,
        "workflow runs",
        Example::WorkflowRunList,
    ),
    endpoint!(
        "get",
        "/workflow_runs/page",
        "Workflow Runs",
        "Search workflow runs",
        "Returns a cursor page filtered by status and creation time, sorted by creation time.",
        false,
        None,
        &[],
        200,
        "workflow run page",
        Example::None,
    ),
    endpoint_with_policy!(
        "post",
        "/scheduler/workflow_runs/claim",
        "Control Plane",
        "Claim workflow runs for scheduling",
        "Service-control endpoint used by scheduler loops to claim runnable workflow runs with a lease.",
        EndpointPolicy::SystemRole(&[
            runinator_models::rbac::SystemRole::Engine,
            runinator_models::rbac::SystemRole::Worker,
            runinator_models::rbac::SystemRole::Agent,
        ]),
        json_body(
            "Scheduler id, lease deadline, statuses, and limit.",
            Example::SchedulerRunClaim,
        ),
        &[],
        200,
        "claimed workflow runs",
        Example::WorkflowRunList,
    ),
    endpoint!(
        "post",
        "/workflows/{id}/runs",
        "Workflow Runs",
        "Start a workflow run",
        "Creates a workflow run from a workflow definition and supplied parameters.",
        false,
        json_body("Workflow run parameters.", Example::WorkflowRunRequest),
        &[],
        202,
        "workflow run accepted",
        Example::WorkflowRun,
    ),
    endpoint!(
        "post",
        "/workflows/{id}/ingress",
        "Ingress",
        "Admit a workflow event",
        "Applies the stored provider-neutral lifecycle policy. Events may start, record, queue, interrupt, or requeue a generation; durable source/event-id retries return the original disposition.",
        false,
        json_body("Opaque ingress event.", Example::IngressEvent),
        &[],
        202,
        "event accepted",
        Example::IngressResponse,
    ),
    endpoint!(
        "post",
        "/pipelines/{id}/ingress",
        "Ingress",
        "Admit a pipeline event",
        "Applies the pipeline admission snapshot. Interrupt cancels the pipeline and all active member workflows; queued events are promoted FIFO after settlement.",
        false,
        json_body("Opaque ingress event.", Example::IngressEvent),
        &[],
        202,
        "event accepted",
        Example::IngressResponse,
    ),
    endpoint!(
        "get",
        "/ingress/admission",
        "Ingress",
        "Inspect an ingress admission",
        "Returns the sole owner and active generation for an organization, scope, and correlation key.",
        false,
        None,
        INGRESS_LOOKUP_PARAMS,
        200,
        "ingress admission",
        Example::IngressAdmission,
    ),
    endpoint!(
        "get",
        "/ingress/admission/events",
        "Ingress",
        "Inspect an ingress event timeline",
        "Returns the ordered durable event ledger, including rejected, queued, claimed, and promoted events.",
        false,
        None,
        INGRESS_LOOKUP_PARAMS,
        200,
        "ingress event timeline",
        Example::IngressTimeline,
    ),
    endpoint!(
        "get",
        "/workflow_runs/{id}",
        "Workflow Runs",
        "Get a workflow run",
        "Fetches a workflow run plus its VM-native execution detail.",
        false,
        None,
        &[],
        200,
        "workflow run",
        Example::WorkflowRun,
    ),
    endpoint_with_policy!(
        "patch",
        "/workflow_runs/{id}",
        "Control Plane",
        "Update a workflow run",
        "Service-control endpoint used by runtime loops to update workflow-run status, state, and active node.",
        EndpointPolicy::SystemRole(&[
            runinator_models::rbac::SystemRole::Engine,
            runinator_models::rbac::SystemRole::Worker,
            runinator_models::rbac::SystemRole::Agent,
        ]),
        json_body("Workflow run status update.", Example::WorkflowRunStatus),
        &[],
        200,
        "workflow run updated",
        Example::TaskResponse,
    ),
    endpoint_with_policy!(
        "post",
        "/scheduler/workflow_runs/{id}/claim/renew",
        "Control Plane",
        "Renew a workflow-run claim",
        "Renews a scheduler lease for a claimed workflow run.",
        EndpointPolicy::SystemRole(&[
            runinator_models::rbac::SystemRole::Engine,
            runinator_models::rbac::SystemRole::Worker,
            runinator_models::rbac::SystemRole::Agent,
        ]),
        json_body(
            "Scheduler id and new lease deadline.",
            Example::SchedulerRunLease,
        ),
        &[],
        200,
        "workflow-run claim renewed",
        Example::TaskResponse,
    ),
    endpoint_with_policy!(
        "post",
        "/scheduler/workflow_runs/{id}/claim/release",
        "Control Plane",
        "Release a workflow-run claim",
        "Releases a scheduler lease for a claimed workflow run.",
        EndpointPolicy::SystemRole(&[
            runinator_models::rbac::SystemRole::Engine,
            runinator_models::rbac::SystemRole::Worker,
            runinator_models::rbac::SystemRole::Agent,
        ]),
        json_body(
            "Scheduler id releasing the claim.",
            Example::SchedulerRunLease,
        ),
        &[],
        200,
        "workflow-run claim released",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/cancel",
        "Workflow Runs",
        "Cancel a workflow run",
        "Requests cancellation for a workflow run and publishes the required runtime control signals.",
        false,
        None,
        &[],
        200,
        "workflow run cancel requested",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/pause",
        "Workflow Runs",
        "Pause a workflow run",
        "Requests that the engine pause a workflow run at a safe runtime boundary.",
        false,
        None,
        &[],
        200,
        "workflow run pause requested",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/resume",
        "Workflow Runs",
        "Resume a workflow run",
        "Requests that a paused workflow run resume execution.",
        false,
        None,
        &[],
        200,
        "workflow run resume requested",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/signals",
        "Workflow Runs",
        "Deliver a signal to a run",
        "Delivers an external signal payload to a parked node in one workflow run.",
        false,
        json_body("Signal name and payload.", Example::WebhookSignal),
        &[],
        200,
        "signal delivered",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/interrupts",
        "Workflow Runs",
        "Request an interrupt on a run",
        "Asks a run to raise an interrupt on its next drive, running the handler region declared \
         for that source. The request is refused and dropped when nothing can service it.",
        false,
        json_body(
            "Interrupt source, payload, and optional target cursor.",
            Example::InterruptRequest,
        ),
        &[],
        200,
        "interrupt requested",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/events/{node_id}",
        "Workflow Runs",
        "Deliver an event to a run",
        "Delivers an event to a parked event_source node, which consumes it and re-subscribes.",
        false,
        json_body("Event type and payload.", Example::EventDelivery),
        &[],
        200,
        "event delivered",
        Example::TaskResponse,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/replay",
        "Workflow Runs",
        "Replay a workflow run",
        "Creates a replay of a workflow run, optionally starting from a specific node id.",
        false,
        json_body("Optional replay start node.", Example::WorkflowRunReplay),
        &[],
        202,
        "workflow run replay accepted",
        Example::WorkflowRun,
    ),
    endpoint!(
        "post",
        "/workflow_runs/{id}/rename",
        "Workflow Runs",
        "Rename a workflow run",
        "Sets or clears the human-readable name of a workflow run.",
        false,
        json_body(
            "New workflow-run name; null clears it.",
            Example::WorkflowRunRename,
        ),
        &[],
        200,
        "workflow run renamed",
        Example::TaskResponse,
    ),
];

const INGRESS_LOOKUP_PARAMS: &[ParamDoc] = &[
    ParamDoc {
        name: "scope",
        location: "query",
        description: "Admission policy scope.",
        required: true,
        example: "release.lifecycle",
    },
    ParamDoc {
        name: "correlation_key",
        location: "query",
        description: "Provider-neutral correlation key.",
        required: true,
        example: "release-42",
    },
];

mod run_operations_store;
pub use run_operations_store::RunOperationsStore;

mod ai_usage_query;
pub use ai_usage_query::AiUsageQuery;

mod workflow_ingress_context;
pub(crate) use workflow_ingress_context::WorkflowIngressContext;

mod replay_plan_query;
pub use replay_plan_query::ReplayPlanQuery;
