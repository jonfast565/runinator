//! Resumable compute calls use the workflow's ordinary effect receipts and continuations.

use super::{
    InstructionOutcome, WorkflowVmStep,
    context::local_context,
    effects::{resolve_workspace_affinity, yield_resolved_effect},
    failure::handle_failure,
};
use runinator_compute::{CallableCatalog, VmEnv};
use runinator_models::{
    invocation::{
        CallableTarget, InvocationEffect, InvocationEffectResult, InvocationModule, InvocationStep,
    },
    value::Value,
    workflow_vm::{
        WorkflowContinuation, WorkflowEffectRequest, WorkflowFrame, WorkflowInvocationFrame,
        WorkflowModule,
    },
    workflows::{WorkflowRetry, WorkflowRetryClass},
};
use std::ops::ControlFlow::{Break, Continue};

pub(super) fn evaluate(
    continuation: WorkflowContinuation,
    workflow: &WorkflowModule,
    invocation: &InvocationModule,
) -> InstructionOutcome {
    if continuation
        .frames
        .iter()
        .any(|frame| matches!(frame, WorkflowFrame::Invocation(_)))
    {
        return Break(handle_failure(
            workflow,
            continuation,
            "compute invocation is still awaiting its settled effect".into(),
        ));
    }
    let context = local_context(&continuation);
    let catalog = CallableCatalog::builtin();
    let result = runinator_compute::start(invocation, &VmEnv::pure(&context, &catalog));
    finish(continuation, workflow, invocation.clone(), result)
}

pub(super) fn resume(
    mut continuation: WorkflowContinuation,
    workflow: &WorkflowModule,
    position: usize,
    value: Value,
) -> WorkflowVmStep {
    let WorkflowFrame::Invocation(frame) = continuation.frames.remove(position) else {
        unreachable!("invocation frame position was checked")
    };
    let context = local_context(&continuation);
    let catalog = CallableCatalog::builtin();
    let result = runinator_compute::resume(
        &frame.module,
        frame.continuation,
        InvocationEffectResult::ok(value),
        &VmEnv::pure(&context, &catalog),
    );
    match finish(continuation, workflow, frame.module, result) {
        Continue(continuation) => super::step(workflow, continuation),
        Break(boundary) => boundary,
    }
}

fn finish(
    mut continuation: WorkflowContinuation,
    workflow: &WorkflowModule,
    module: InvocationModule,
    result: InvocationStep,
) -> InstructionOutcome {
    match result {
        InvocationStep::Complete { value } => {
            continuation.stack.push(value);
            continuation.instruction_pointer += 1;
            Continue(continuation)
        }
        InvocationStep::Failed { message } => {
            Break(handle_failure(workflow, continuation, message))
        }
        InvocationStep::Goto { target } => {
            let Some(location) = workflow
                .source_map
                .iter()
                .find(|location| location.node_id == target)
            else {
                return Break(handle_failure(
                    workflow,
                    continuation,
                    format!("compute goto has no frozen target '{target}'"),
                ));
            };
            continuation.instruction_pointer = location.instruction_start;
            Continue(continuation)
        }
        InvocationStep::Yield {
            effect,
            continuation: nested,
        } => {
            let mut context = local_context(&continuation);
            if let Some(frame) = nested.current()
                && let Some(locals) = context.get_mut("let").and_then(Value::as_object_mut)
            {
                for (name, value) in &frame.locals {
                    locals.insert(name.clone(), value.clone());
                }
            }
            let request =
                match package_request(*effect, &context, workflow.workspace_affinity.clone()) {
                    Ok(request) => request,
                    Err(message) => return Break(handle_failure(workflow, continuation, message)),
                };
            continuation
                .frames
                .push(WorkflowFrame::Invocation(WorkflowInvocationFrame {
                    module,
                    continuation: *nested,
                }));
            let pointer = continuation.instruction_pointer;
            let mut boundary = yield_resolved_effect(continuation, request);
            if let WorkflowVmStep::Yield { continuation, .. } = &mut boundary {
                // Evaluate remains the frozen instruction until its nested invocation completes.
                continuation.instruction_pointer = pointer;
            }
            Break(boundary)
        }
    }
}

fn package_request(
    effect: InvocationEffect,
    context: &Value,
    workspace_affinity: Option<Value>,
) -> Result<WorkflowEffectRequest, String> {
    let CallableTarget::Packaged { binding } = &effect.target else {
        return Err(format!(
            "durable compute call '{}' requires an immutable package binding",
            effect.target.display_name()
        ));
    };
    if effect.names.len() != effect.args.len()
        || effect.names.iter().any(String::is_empty)
        || effect
            .names
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != effect.names.len()
    {
        return Err("packaged compute arguments must retain every declared parameter name".into());
    }
    let mut required_labels = std::collections::BTreeMap::new();
    required_labels.insert(
        "runner".into(),
        effect
            .policy
            .runner
            .clone()
            .unwrap_or_else(|| runinator_models::packages::PACKAGES_RUNNER_LABEL.into()),
    );
    let mut retry = WorkflowRetry::default();
    if let Some(policy) = &effect.policy.retry {
        retry.max_attempts = policy.max_attempts;
        retry.backoff_base_seconds = policy
            .backoff_base_seconds
            .unwrap_or(retry.backoff_base_seconds);
        retry.backoff_max_seconds = policy
            .backoff_max_seconds
            .unwrap_or(retry.backoff_max_seconds);
        retry.jitter = policy.jitter;
        retry.retry_on = match policy.retry_on.as_deref() {
            None | Some("any") => WorkflowRetryClass::Any,
            Some("failure") => WorkflowRetryClass::Failure,
            Some("timeout") => WorkflowRetryClass::Timeout,
            Some(value) => return Err(format!("unknown compute retry class '{value}'")),
        };
    }
    let idempotency_key = effect
        .policy
        .idempotency_key
        .as_ref()
        .map(|key| {
            runinator_compute::resolve_value_refs(key, context).map_err(|error| error.to_string())
        })
        .transpose()?;
    let input = if binding.implementation
        == runinator_models::packages::PackageExportImplementation::InlineCode
    {
        super::foreign_code::enrich_inline_code_input(effect.to_parameters(), context)?
    } else if binding.authoring_provider.as_deref() == Some("std") && binding.export_name == "code"
    {
        super::foreign_code::enrich_foreign_code_input(effect.to_parameters(), context)?
    } else {
        effect.to_parameters()
    };
    Ok(WorkflowEffectRequest::Action {
        provider: runinator_models::packages::PACKAGES_PROVIDER.into(),
        function: runinator_models::packages::PACKAGES_INVOKE.into(),
        input: runinator_models::json!({"input":input}),
        timeout_seconds: effect.policy.timeout_seconds,
        retry,
        tags: effect.policy.tags,
        required_labels,
        workspace_affinity: resolve_workspace_affinity(workspace_affinity, context)?,
        execution_profile: None,
        idempotency_key,
        package_binding: Some(Box::new(binding.clone())),
    })
}
