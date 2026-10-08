use super::*;

#[tauri::command]
pub async fn workflow_contract_impact(
    state: State<'_, CommandCenterState>,
    workflow: WorkflowDefinition,
) -> CommandResult<runinator_models::workflow_contracts::WorkflowContractImpact> {
    let id = workflow
        .id
        .ok_or_else(|| CommandError::Unexpected("workflow id is required".into()))?;
    let url = build_state_url(&state, &format!("workflows/{id}/contract-impact")).await?;
    let response = runinator_platform::http::send_async_builder(
        state.client.read().await.post(url.clone()).json(&workflow),
    )
    .await?;
    Ok(handle_response(url, response).await?.json().await?)
}
use runinator_models::{api_routes::API_PACKS_IMPORT, bundles::PackImportResult};

#[tauri::command]
pub async fn fetch_workflow_revisions(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
    limit: Option<i64>,
) -> CommandResult<Vec<runinator_models::revisions::WorkflowRevision>> {
    get_json(
        &state,
        &format!(
            "workflows/{workflow_id}/revisions?limit={}",
            limit.unwrap_or(50)
        ),
    )
    .await
}

#[tauri::command]
pub async fn fetch_workflow_revision(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
    revision: i64,
) -> CommandResult<runinator_models::revisions::WorkflowRevision> {
    get_json(
        &state,
        &format!("workflows/{workflow_id}/revisions/{revision}"),
    )
    .await
}

#[tauri::command]
pub async fn restore_workflow_revision(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
    revision: i64,
    contract_override_reason: Option<String>,
) -> CommandResult<WorkflowDefinition> {
    let mut url = build_state_url(
        &state,
        &format!("workflows/{workflow_id}/revisions/{revision}/restore"),
    )
    .await?;
    if let Some(reason) = contract_override_reason {
        url.query_pairs_mut()
            .append_pair("contract_override_reason", &reason);
    }
    let response =
        runinator_platform::http::send_async_builder(state.client.read().await.post(url.clone()))
            .await?;
    Ok(handle_response(url, response).await?.json().await?)
}

#[tauri::command]
pub async fn fetch_workflows(
    state: State<'_, CommandCenterState>,
) -> CommandResult<Vec<WorkflowDefinition>> {
    get_json(&state, "workflows").await
}

#[tauri::command]
pub async fn save_workflow(
    state: State<'_, CommandCenterState>,
    workflow: WorkflowDefinition,
    contract_override_reason: Option<String>,
) -> CommandResult<WorkflowDefinition> {
    super::runs::save_workflow_to_service(&state, &workflow, contract_override_reason.as_deref())
        .await
}

#[tauri::command]
pub async fn simulate_workflow(
    state: State<'_, CommandCenterState>,
    request: WorkflowSimulateRequest,
) -> CommandResult<Value> {
    let body =
        serde_json::to_value(&request).map_err(|err| CommandError::Unexpected(err.to_string()))?;
    post_json(&state, API_WORKFLOWS_SIMULATE, &body).await
}

#[tauri::command]
pub async fn save_workflow_bundle(
    state: State<'_, CommandCenterState>,
    request: WorkflowBundle,
) -> CommandResult<WorkflowBundle> {
    let pack = runinator_pack_wire::pack::build_pack_zip(&request, None, None)
        .map_err(|error| CommandError::Unexpected(error.to_string()))?;
    let imported: PackImportResult = serde_json::from_value(
        post_bytes(
            &state,
            &format!("{API_PACKS_IMPORT}?overwrite=true"),
            "application/zip",
            pack,
        )
        .await?,
    )
    .map_err(|error| CommandError::Unexpected(error.to_string()))?;
    let result = imported.workflows;
    let Some(workflow_id) = result.workflows.first().and_then(|workflow| workflow.id) else {
        return Ok(result);
    };
    get_json(&state, &format!("workflows/{workflow_id}/export")).await
}

#[tauri::command]
pub async fn save_workflow_rexrap(
    state: State<'_, CommandCenterState>,
    request: WorkflowRexRapSaveRequest,
) -> CommandResult<WorkflowBundle> {
    let url = build_state_url(&state, "rexrap/import").await?;
    let response = runinator_platform::http::send_async_builder(
        state.client.read().await.post(url.clone()).json(&request),
    )
    .await?;
    let response = handle_response(url, response).await?;
    let result = response.json::<WorkflowBundle>().await?;
    let Some(workflow_id) = result.workflows.first().and_then(|workflow| workflow.id) else {
        return Ok(result);
    };
    get_json(&state, &format!("workflows/{workflow_id}/export")).await
}

#[tauri::command]
pub fn compile_rexrap(source: String, enabled: bool) -> CommandResult<WorkflowDefinition> {
    let options = CompileOptions {
        enabled,
        providers: runinator_provider_catalog::metadata(),
        ..CompileOptions::default()
    };
    runinator_rexrap::compile_str(&source, &options)
        .map_err(|err| CommandError::Unexpected(err.to_string()))
}

#[tauri::command]
pub fn analyze_rexrap(
    source: String,
    source_path: Option<String>,
    document: Option<String>,
) -> CommandResult<Vec<DiagnosticSummary>> {
    if document.as_deref() == Some("pipeline") {
        return match runinator_rexrap::parse_pipeline_str(&source) {
            Ok(_) => Ok(Vec::new()),
            Err(error) => Ok(vec![rexrap_error_to_summary(error, &source)]),
        };
    }
    let providers = runinator_provider_catalog::metadata();
    let workflow_signatures = source_path
        .as_deref()
        .map(std::path::Path::new)
        .map(|path| crate::pack_dev::rexrap_context_workflow_signatures(path, Some(&source)))
        .transpose()?
        .unwrap_or_default();
    // a parse failure is itself a finding, so surface it as a diagnostic instead of an error.
    let diagnostics = match runinator_rexrap::analyze_source_with_options(
        &source,
        &providers,
        runinator_rexrap::TypePolicy::Strict,
        &workflow_signatures,
    ) {
        Ok(diagnostics) => diagnostics,
        Err(err) => return Ok(vec![rexrap_error_to_summary(err, &source)]),
    };
    let summaries = diagnostics
        .into_iter()
        .map(|diagnostic| {
            let (line, column) = diagnostic.span.line_col(&source);
            let severity = match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            DiagnosticSummary {
                start: diagnostic.span.start,
                end: diagnostic.span.end,
                line,
                column,
                severity: severity.to_string(),
                message: diagnostic.message,
            }
        })
        .collect();
    Ok(summaries)
}

#[tauri::command]
pub fn complete_rexrap(
    request: runinator_rexrap_ide::RexRapCompletionRequest,
) -> CommandResult<runinator_rexrap_ide::RexRapCompletionResponse> {
    Ok(runinator_rexrap_ide::complete_source(request))
}

#[tauri::command]
pub fn hover_rexrap(
    request: runinator_rexrap_ide::RexRapHoverRequest,
) -> CommandResult<Option<runinator_rexrap_ide::RexRapHoverResponse>> {
    Ok(runinator_rexrap_ide::hover_source(request))
}

#[tauri::command]
pub fn format_rexrap(source: String, document: Option<String>) -> CommandResult<String> {
    if document.as_deref() == Some("pipeline") {
        return runinator_rexrap::parse_pipeline_str(&source)
            .map(|bundle| runinator_rexrap::pipeline_to_rexrapp(&bundle))
            .map_err(|err| CommandError::Unexpected(err.to_string()));
    }
    runinator_rexrap::format_str(&source).map_err(|err| CommandError::Unexpected(err.to_string()))
}

/// resolve an authored REXRAP expression against a sample context (e.g. a prior run's data) so the editor
/// can preview the value a reference/transform/compute expression produces. evaluates the pure
/// compute tier (stdlib + higher-order intrinsics) but not effectful ops, so a preview never runs
/// side effects; an unresolvable reference or effectful call surfaces as a command error.
#[tauri::command]
pub fn evaluate_expression(source: String, context: Value) -> CommandResult<Value> {
    let ctx = runinator_models::value::Value::from(context);
    let resolved = runinator_rexrap::evaluate_fragment(
        &source,
        runinator_rexrap::RexRapFragmentKind::Expression,
        &ctx,
        &runinator_rexrap::CompileOptions::default(),
    )
    .map_err(|err| CommandError::Unexpected(err.to_string()))?;
    serde_json::to_value(&resolved).map_err(|err| CommandError::Unexpected(err.to_string()))
}

/// flatten a `RexRapError` into a single error diagnostic anchored to its span when it has one.
fn rexrap_error_to_summary(err: runinator_rexrap::RexRapError, source: &str) -> DiagnosticSummary {
    use runinator_rexrap::RexRapError;
    let span = match &err {
        RexRapError::Syntax { span, .. } | RexRapError::Semantic { span, .. } => Some(*span),
        _ => None,
    };
    let (start, end, line, column) = match span {
        Some(span) => {
            let (line, column) = span.line_col(source);
            (span.start, span.end, line, column)
        }
        None => (0, 0, 1, 1),
    };
    DiagnosticSummary {
        start,
        end,
        line,
        column,
        severity: "error".to_string(),
        message: err.to_string(),
    }
}

#[tauri::command]
pub fn decompile_to_rexrap(workflow: WorkflowDefinition) -> CommandResult<String> {
    runinator_rexrap::decompile(&workflow).map_err(|err| CommandError::Unexpected(err.to_string()))
}

#[tauri::command]
pub fn render_rexrap_program(program: Value) -> CommandResult<String> {
    runinator_rexrap::render_compute_program(&program.into())
        .map_err(|err| CommandError::Unexpected(err.to_string()))
}

#[tauri::command]
pub async fn delete_workflow(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
) -> CommandResult<TaskResponse> {
    let url = build_state_url(&state, &format!("workflows/{workflow_id}")).await?;
    let response =
        runinator_platform::http::send_async_builder(state.client.read().await.delete(url.clone()))
            .await?;
    let response = handle_response(url, response).await?;
    Ok(response.json::<TaskResponse>().await?)
}

#[tauri::command]
pub async fn duplicate_workflow(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
    bump: Option<String>,
) -> CommandResult<WorkflowDefinition> {
    let bump = bump.unwrap_or_else(|| "minor".into());
    let url = build_state_url(
        &state,
        &format!("workflows/{workflow_id}/duplicate?bump={bump}"),
    )
    .await?;
    let response =
        runinator_platform::http::send_async_builder(state.client.read().await.post(url.clone()))
            .await?;
    let response = handle_response(url, response).await?;
    Ok(response.json::<WorkflowDefinition>().await?)
}

#[tauri::command]
pub async fn fetch_workflow_triggers(
    state: State<'_, CommandCenterState>,
    workflow_id: Uuid,
) -> CommandResult<Vec<WorkflowTrigger>> {
    get_json(&state, &format!("workflows/{workflow_id}/triggers")).await
}

#[tauri::command]
pub async fn save_workflow_trigger(
    state: State<'_, CommandCenterState>,
    trigger: WorkflowTrigger,
    creating: bool,
) -> CommandResult<WorkflowTrigger> {
    let path = if creating {
        format!("workflows/{}/triggers", trigger.workflow_id)
    } else {
        let id = trigger
            .id
            .ok_or_else(|| CommandError::Unexpected("missing workflow trigger id".into()))?;
        format!("workflow_triggers/{id}")
    };
    let url = build_state_url(&state, &path).await?;
    let response = if creating {
        runinator_platform::http::send_async_builder(
            state.client.read().await.post(url.clone()).json(&trigger),
        )
        .await?
    } else {
        runinator_platform::http::send_async_builder(
            state.client.read().await.patch(url.clone()).json(&trigger),
        )
        .await?
    };
    let response = handle_response(url, response).await?;
    Ok(response.json::<WorkflowTrigger>().await?)
}

#[tauri::command]
pub async fn delete_workflow_trigger(
    state: State<'_, CommandCenterState>,
    trigger_id: Uuid,
) -> CommandResult<TaskResponse> {
    let url = build_state_url(&state, &format!("workflow_triggers/{trigger_id}")).await?;
    let response =
        runinator_platform::http::send_async_builder(state.client.read().await.delete(url.clone()))
            .await?;
    let response = handle_response(url, response).await?;
    Ok(response.json::<TaskResponse>().await?)
}

#[tauri::command]
pub async fn fetch_due_triggers(
    state: State<'_, CommandCenterState>,
) -> CommandResult<Vec<WorkflowTrigger>> {
    get_json(&state, "workflow_triggers/due").await
}

#[tauri::command]
pub async fn create_trigger_run(
    state: State<'_, CommandCenterState>,
    trigger_id: Uuid,
    parameters: Value,
    debug: bool,
) -> CommandResult<Value> {
    post_json(
        &state,
        &format!("workflow_triggers/{trigger_id}/runs"),
        &json!({ "parameters": parameters, "debug": debug }),
    )
    .await
}

#[tauri::command]
pub async fn export_workflow_bundle(
    state: State<'_, CommandCenterState>,
    workflow_id: Option<Uuid>,
) -> CommandResult<WorkflowBundle> {
    let path = match workflow_id {
        Some(workflow_id) => format!("workflows/{workflow_id}/export"),
        None => "workflows/export".to_string(),
    };
    get_json(&state, &path).await
}
