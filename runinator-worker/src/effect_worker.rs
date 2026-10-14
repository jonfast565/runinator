//! Provider execution for the workflow VM's generic effect protocol.

use std::{
    sync::{Arc, Mutex as StdMutex, mpsc::Receiver},
    time::Duration,
};

use crate::WorkerControlPlane;
use runinator_broker_core::{Broker, BrokerError, EffectDelivery, EffectResultMessage};
use runinator_comm::{ConsumerProfile, EffectResult, EffectResultKind};
use runinator_models::orchestration::IdempotencyClaim;
use runinator_models::orchestration::IdempotentActionResult;
use runinator_models::runs::EffectArtifact;
use runinator_models::runs::ProviderTerminalControl;
use runinator_models::runs::RunStatus;
use runinator_models::value::Value;
use runinator_models::workflow_vm::WorkflowEffectRequest;
use runinator_models::workflow_vm::WorkflowEffectStatus;
use runinator_models::workflows::WorkflowAction;
use runinator_models::workflows::WorkflowObject;
use runinator_models::workspaces::WorkspaceAffinity;
use runinator_platform::env;
use runinator_platform::errors::SendableError;
use runinator_platform::errors::error_code_or_unknown;
use runinator_plugin::provider::ProviderEventSink;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::{sync::Notify, task::JoinSet};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    executor,
    package_cache::{INPUT_KEY, PackageCache, prepare_invocation},
    provider_repository::ProviderFactory,
    secrets::{is_transient_secret_error, resolve_secret_refs},
};

const RECEIVE_RETRY_BACKOFF: Duration = Duration::from_secs(1);
const SECRET_RETRY_BACKOFF: Duration = Duration::from_secs(5);

pub(crate) async fn run_provider_effect_loop(
    runtime: ProviderEffectRuntime,
) -> Result<(), SendableError> {
    let ProviderEffectRuntime {
        broker,
        profile,
        api_client,
        providers,
        max_concurrent_effects,
        shutdown_grace,
        in_flight,
        result_outbox,
        shutdown,
        events,
        drained,
    } = runtime;
    let consumer = profile.id.clone();
    let executor_replica_id = profile.replica_id;
    let permits = Arc::new(tokio::sync::Semaphore::new(max_concurrent_effects.max(1)));
    let cache = Arc::new(PackageCache::new(api_client.clone()));
    let mut tasks = JoinSet::new();
    info!("worker VM provider-effect loop started");

    loop {
        if drained.load(Ordering::Acquire) {
            tokio::select! {
                _ = shutdown.notified() => break,
                _ = tokio::time::sleep(Duration::from_secs(1)) => continue,
            }
        }
        let permit = tokio::select! {
            _ = shutdown.notified() => break,
            Some(result) = tasks.join_next(), if !tasks.is_empty() => {
                if let Err(error) = result {
                    error!(%error, "provider-effect task join failed");
                }
                continue;
            }
            permit = permits.clone().acquire_owned() => permit
                .map_err(|error| crate::errors::CONCURRENCY_CLOSED.error(error))?,
        };
        let delivery = tokio::select! {
            _ = shutdown.notified() => {
                drop(permit);
                break;
            }
            result = broker.receive_effect_for(&profile) => match result {
                Ok(delivery) => delivery,
                Err(error @ BrokerError::Unauthorized(_)) => {
                    return Err(crate::broker::broker_error("receive_effect", error));
                }
                Err(error) => {
                    drop(permit);
                    error!(error_code = error_code_or_unknown(&error), %error, "failed to receive provider effect");
                    tokio::select! {
                        _ = shutdown.notified() => break,
                        _ = tokio::time::sleep(RECEIVE_RETRY_BACKOFF) => continue,
                    }
                }
            }
        };
        let broker = broker.clone();
        let consumer = consumer.clone();
        let api_client = api_client.clone();
        let providers = providers.clone();
        let cache = cache.clone();
        let in_flight = in_flight.clone();
        let result_outbox = result_outbox.clone();
        let events = events.clone();
        tasks.spawn(async move {
            let _permit = permit;
            if let Err(error) = process_provider_effect(
                ProviderEffectContext {
                    broker,
                    consumer,
                    executor_replica_id,
                    api_client,
                    providers,
                    cache,
                    in_flight,
                    result_outbox,
                    events,
                },
                delivery,
            )
            .await
            {
                error!(error_code = error_code_or_unknown(error.as_ref()), %error, "provider effect failed");
            }
        });
    }
    let drain = async {
        while let Some(result) = tasks.join_next().await {
            if let Err(error) = result {
                error!(%error, "provider-effect task join failed during shutdown");
            }
        }
    };
    if tokio::time::timeout(shutdown_grace, drain).await.is_err() {
        warn!(
            shutdown_grace_secs = shutdown_grace.as_secs(),
            "provider effects exceeded shutdown grace; aborting them"
        );
        tasks.abort_all();
        while let Some(result) = tasks.join_next().await {
            if let Err(error) = result
                && !error.is_cancelled()
            {
                error!(%error, "provider-effect task join failed after abort");
            }
        }
    }
    Ok(())
}
async fn process_provider_effect(
    context: ProviderEffectContext,
    delivery: EffectDelivery,
) -> Result<(), SendableError> {
    let ProviderEffectContext {
        broker,
        consumer,
        executor_replica_id,
        api_client,
        providers,
        cache,
        in_flight,
        result_outbox,
        events,
    } = context;
    let expires_at = delivery.expires_at;
    if delivery.is_expired_at(chrono::Utc::now()) {
        warn!(
            effect_id = %delivery.command.effect_id,
            ?expires_at,
            "discarding expired provider effect without executing it"
        );
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    }
    let command = delivery.command;
    command
        .ensure_supported()
        .map_err(|error| -> SendableError { Box::new(error) })?;
    runinator_observability::telemetry::apply_trace_context(
        &tracing::Span::current(),
        &command.trace_context,
    );
    let WorkflowEffectRequest::Action {
        provider,
        function,
        input,
        timeout_seconds,
        tags,
        required_labels,
        workspace_affinity,
        execution_profile,
        idempotency_key,
        package_binding,
        ..
    } = command.request.clone()
    else {
        publish_terminal(
            broker.as_ref(),
            result_outbox.as_ref(),
            &command,
            WorkflowEffectStatus::Failed,
            None,
            Some("provider worker received a non-provider effect".into()),
        )
        .await?;
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    };

    let execution_policy = if package_binding.is_some() {
        match api_client.package_execution_policy().await {
            Ok(policy) => policy,
            Err(error) if error.is_transient() => {
                warn!(effect_id = %command.effect_id, %error, "returning provider effect after transient execution-policy failure");
                tokio::time::sleep(SECRET_RETRY_BACKOFF).await;
                broker
                    .nack_effect(&consumer, delivery.delivery_id)
                    .await
                    .map_err(|error| crate::broker::broker_error("nack_effect", error))?;
                return Ok(());
            }
            Err(error) => {
                publish_terminal(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    WorkflowEffectStatus::Failed,
                    None,
                    Some(format!("could not obtain execution policy: {error}")),
                )
                .await?;
                broker
                    .ack_effect(&consumer, delivery.delivery_id)
                    .await
                    .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
                return Ok(());
            }
        }
    } else {
        runinator_models::packages::PackageExecutionPolicy::ContainerOnly
    };
    let input = match resolve_secret_refs(&api_client, command.workflow_run_id, input).await {
        Ok(input) => input,
        Err(error) if is_transient_secret_error(&error) => {
            warn!(effect_id = %command.effect_id, %error, "returning provider effect after transient secret resolution failure");
            tokio::time::sleep(SECRET_RETRY_BACKOFF).await;
            broker
                .nack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("nack_effect", error))?;
            return Ok(());
        }
        Err(error) => {
            crate::metrics::secret_resolution_failure();
            publish_terminal(
                broker.as_ref(),
                result_outbox.as_ref(),
                &command,
                WorkflowEffectStatus::Failed,
                None,
                Some(format!("failed to resolve action secrets: {error}")),
            )
            .await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
    };
    if provider == runinator_models::packages::PACKAGES_PROVIDER && package_binding.is_none() {
        publish_terminal(
            broker.as_ref(),
            result_outbox.as_ref(),
            &command,
            WorkflowEffectStatus::Failed,
            None,
            Some("package invocation requires an immutable binding".into()),
        )
        .await?;
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    }
    let (input, _package_lease) = if let Some(binding) = package_binding.as_ref() {
        let prepared = async {
            if provider != runinator_models::packages::PACKAGES_PROVIDER
                || function != runinator_models::packages::PACKAGES_INVOKE
            {
                return Err(crate::errors::FUNCTION_BINDING_UNRESOLVED
                    .error("bound effects must invoke the packages provider"));
            }
            let authored = input.get(INPUT_KEY).cloned().ok_or_else(|| {
                crate::errors::FUNCTION_BINDING_UNRESOLVED.error("package input wrapper is missing")
            })?;
            prepare_invocation(
                &cache,
                &api_client,
                binding,
                authored,
                runinator_models::json!({
                    "package": binding.package_name,
                    "package_binding": binding,
                    "export": binding.export_name,
                    "version": binding.version,
                    "artifact_digest": binding.artifact_digest,
                    "workflow_run_id": command.workflow_run_id,
                    "effect_id": command.effect_id,
                    "attempt": command.attempt,
                }),
            )
            .await
        }
        .await;
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                publish_terminal(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    WorkflowEffectStatus::Failed,
                    None,
                    Some(error.to_string()),
                )
                .await?;
                broker
                    .ack_effect(&consumer, delivery.delivery_id)
                    .await
                    .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
                return Ok(());
            }
        };
        let mut parameters = prepared.parameters;
        parameters
            .as_object_mut()
            .ok_or_else(|| {
                crate::errors::FUNCTION_BINDING_UNRESOLVED
                    .error("package parameters must be an object")
            })?
            .insert(
                runinator_models::packages::INVOKE_EXECUTION_POLICY.into(),
                Value::encode(&execution_policy)?,
            );
        if execution_policy == runinator_models::packages::PackageExecutionPolicy::ContainerOnly
            && binding.namespace.as_deref() == Some("runinator.builtin")
            && binding.package_name == "std"
            && binding.export_name == "code"
            && binding.implementation
                == runinator_models::packages::PackageExportImplementation::Handler
        {
            publish_terminal(broker.as_ref(), result_outbox.as_ref(), &command,
                WorkflowEffectStatus::Failed, None,
                Some("legacy std.code requires a host wrapper; recompile the workflow against the current inline_code package release for Enterprise execution".into())).await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
        (parameters, Some(prepared.package))
    } else {
        (input, None)
    };
    let input = crate::file_inputs::materialize(
        &api_client,
        command.effect_id,
        command.workflow_run_id,
        input,
    )
    .await?;
    let profile_lease = match execution_profile.as_ref() {
        Some(binding) => {
            let materialized = if provider == "__runinator_adapter" {
                crate::execution_profiles::materialize_for_adapter(
                    &api_client,
                    command.effect_id,
                    binding,
                )
                .await
            } else {
                crate::execution_profiles::materialize(
                    &api_client,
                    command.effect_id,
                    command.workflow_run_id,
                    binding,
                )
                .await
            };
            match materialized {
                Ok(lease) => Some(lease),
                Err(error) => {
                    publish_terminal(
                        broker.as_ref(),
                        result_outbox.as_ref(),
                        &command,
                        WorkflowEffectStatus::Failed,
                        None,
                        Some(format!("execution profile unavailable: {error}")),
                    )
                    .await?;
                    broker
                        .ack_effect(&consumer, delivery.delivery_id)
                        .await
                        .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
                    return Ok(());
                }
            }
        }
        None => None,
    };
    if provider == "__runinator_adapter" {
        let Some(effective_timeout) = remaining_action_timeout(
            timeout_seconds.unwrap_or(120).clamp(1, 600),
            expires_at,
            chrono::Utc::now(),
        ) else {
            warn!(effect_id = %command.effect_id, "adapter poll expired during preparation; skipping execution");
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        };
        let Some(registration) = in_flight.register(command.effect_id) else {
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        };
        let token = registration.action.token.clone();
        let mut required_scopes = input
            .get("required_scopes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|scope| !scope.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        // Revisions created before required scopes were frozen only supported GitHub profiles.
        if required_scopes.is_empty() && input.get("kind").and_then(Value::as_str) == Some("github")
        {
            required_scopes.push("github".into());
        }
        let result = match profile_lease.as_ref() {
            Some(lease) => {
                let missing = required_scopes
                    .iter()
                    .filter(|scope| !lease.credential_scopes.contains(scope))
                    .cloned()
                    .collect::<Vec<_>>();
                if missing.is_empty() {
                    crate::adapter_poll::AdapterPoll {
                        input: input.clone(),
                        profile: lease.context.clone(),
                        timeout: Duration::from_secs(effective_timeout as u64),
                        cancellation: token.clone(),
                    }
                    .execute()
                    .await
                } else {
                    Err(format!(
                        "execution profile is missing adapter credential scopes: {}",
                        missing.join(", ")
                    ))
                }
            }
            None => Err("adapter poll requires an execution profile".into()),
        };
        let execution = registration.finish();
        if token.is_cancelled() {
            if execution.should_redeliver(RunStatus::Canceled) {
                broker
                    .nack_effect(&consumer, delivery.delivery_id)
                    .await
                    .map_err(|error| crate::broker::broker_error("nack_effect", error))?;
                return Ok(());
            }
            publish_terminal(
                broker.as_ref(),
                result_outbox.as_ref(),
                &command,
                WorkflowEffectStatus::Canceled,
                None,
                Some("adapter poll canceled".into()),
            )
            .await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
        match result {
            Ok(output) => {
                publish_terminal(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    WorkflowEffectStatus::Succeeded,
                    Some(output),
                    None,
                )
                .await?;
            }
            Err(error) => {
                publish_terminal(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    WorkflowEffectStatus::Failed,
                    None,
                    Some(error),
                )
                .await?;
            }
        }
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    }
    // take the effect's executor lease before running it. this is best-effort and deliberately not
    // durable: it is what the replica views and the stale-replica reaper read, and losing it must
    // never stop the effect from executing or settling.
    if let Some(replica_id) = executor_replica_id {
        let mut claim = EffectResult::claimed(&command, replica_id);
        claim.event_id = stable_event_id(command.effect_id, "claim");
        if let Err(error) =
            publish_result(broker.as_ref(), result_outbox.as_ref(), &mut claim, false).await
        {
            warn!(effect_id = %command.effect_id, %error, "failed to publish effect executor claim");
        }
    }
    let workspace_remaining = remaining_action_timeout(
        timeout_seconds.unwrap_or(runinator_models::workflow_vm::DEFAULT_ACTION_TIMEOUT_SECONDS),
        expires_at,
        chrono::Utc::now(),
    )
    .unwrap_or(0);
    let workspace_deadline =
        std::time::Instant::now() + Duration::from_secs(workspace_remaining.max(0) as u64);
    let workspace_phases = crate::durable_workspace::WorkspacePhaseReporter::default();
    let result_only_checkpoint = provider == "workspace" && function == "checkpoint";
    let portable_workspace = if let Some(value) = workspace_affinity
        .as_ref()
        .filter(|value| value.get("key").is_some())
    {
        let restored = match executor_replica_id {
            Some(replica_id) => {
                crate::durable_workspace::ActiveWorkspace::restore(
                    &api_client,
                    value,
                    replica_id,
                    workspace_deadline,
                    workspace_phases.clone(),
                    !result_only_checkpoint,
                    !result_only_checkpoint || runinator_workspace::has_result_references(&input),
                )
                .await
            }
            None => Err(runinator_models::errors::WORKSPACE_INVALID
                .error("portable workspace requires a registered worker")),
        };
        match restored {
            Ok(workspace) => Some(workspace),
            Err(error) => {
                publish_workspace_phases(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    workspace_phases.drain(),
                )
                .await?;
                publish_terminal(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    WorkflowEffectStatus::Failed,
                    None,
                    Some(error.to_string()),
                )
                .await?;
                broker
                    .ack_effect(&consumer, delivery.delivery_id)
                    .await
                    .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
                return Ok(());
            }
        }
    } else {
        None
    };
    if let Some(workspace) = &portable_workspace {
        publish_workspace_phases(
            broker.as_ref(),
            result_outbox.as_ref(),
            &command,
            workspace.drain_phases(),
        )
        .await?;
    }
    let workspace_affinity = if let Some(workspace) = &portable_workspace {
        Some(workspace.exposed()?)
    } else {
        expose_workspace_path(workspace_affinity).await?
    };
    let input = match runinator_workspace::resolve_results(
        &input,
        portable_workspace
            .as_ref()
            .map(|workspace| workspace.results()),
    ) {
        Ok(input) => input,
        Err(error) => {
            publish_terminal(
                broker.as_ref(),
                result_outbox.as_ref(),
                &command,
                WorkflowEffectStatus::Failed,
                None,
                Some(error.to_string()),
            )
            .await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
    };
    let configuration = WorkflowObject::from_value(input.clone()).map_err(|message| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            message,
        )) as SendableError
    })?;
    let configured_timeout =
        timeout_seconds.unwrap_or(runinator_models::workflow_vm::DEFAULT_ACTION_TIMEOUT_SECONDS);
    let Some(effective_timeout) =
        remaining_action_timeout(configured_timeout, expires_at, chrono::Utc::now())
    else {
        warn!(effect_id = %command.effect_id, ?expires_at, "provider effect expired during input preparation; skipping execution");
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    };
    let mut action = WorkflowAction {
        provider,
        function,
        timeout_seconds: effective_timeout,
        configuration,
        mcp_enabled: false,
        tags,
        required_labels,
        workspace_affinity,
        execution_profile,
        idempotency_key: idempotency_key.clone(),
        package_binding: package_binding.map(|binding| *binding),
    };
    if let Some(lease) = profile_lease.as_ref() {
        let metadata = crate::executor::execution_profile_metadata(&providers, &action, &input)
            .map_err(std::io::Error::other)?;
        if metadata.support == runinator_models::providers::ExecutionProfileSupport::Unsupported {
            publish_terminal(
                broker.as_ref(),
                result_outbox.as_ref(),
                &command,
                WorkflowEffectStatus::Failed,
                None,
                Some(format!(
                    "provider '{}' does not support isolated execution profiles",
                    action.provider
                )),
            )
            .await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
        let missing = metadata
            .credential_scopes
            .iter()
            .filter(|scope| !lease.credential_scopes.contains(scope))
            .cloned()
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            publish_terminal(
                broker.as_ref(),
                result_outbox.as_ref(),
                &command,
                WorkflowEffectStatus::Failed,
                None,
                Some(format!(
                    "execution profile does not satisfy provider credential scopes: {}",
                    missing.join(", ")
                )),
            )
            .await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
    }
    let provider_name = action.provider.clone();
    let function_name = action.function.clone();
    runinator_tui::activity(
        "worker",
        format!("executing {provider_name}.{function_name}"),
        Some(Duration::from_secs(action.timeout_seconds.max(0) as u64)),
    );
    let idempotency_acquired = match api_client
        .claim_idempotency_key(
            &command.idempotency_key,
            command.effect_id,
            command.workflow_run_id,
            action.timeout_seconds,
        )
        .await
    {
        Ok(IdempotencyClaim::Completed { result }) => {
            let recorded = result.decode::<IdempotentActionResult>()?;
            let mut replay = EffectResult::status(
                &command,
                if recorded.success {
                    WorkflowEffectStatus::Succeeded
                } else {
                    WorkflowEffectStatus::Failed
                },
                recorded.output_json.clone(),
                recorded.message,
            );
            if recorded.success
                && let Some(workspace) = &portable_workspace
            {
                let restored = if let Some(commit) = recorded.workspace_commit {
                    if commit.snapshot.origin.effect_id() != Some(command.effect_id) {
                        Err(runinator_models::errors::WORKSPACE_INVALID.error(
                            "a workspace write requires an idempotency key unique to its effect",
                        ))
                    } else {
                        workspace
                            .rebind_cached_commit(&api_client, commit)
                            .await
                            .map(Some)
                    }
                } else {
                    workspace
                        .save(
                            &api_client,
                            recorded.output_json.as_ref(),
                            result_only_checkpoint,
                        )
                        .await
                };
                publish_workspace_phases(
                    broker.as_ref(),
                    result_outbox.as_ref(),
                    &command,
                    workspace.drain_phases(),
                )
                .await?;
                replay.workspace_commit = match restored {
                    Ok(commit) => commit.map(Box::new),
                    Err(error) => {
                        publish_terminal(
                            broker.as_ref(),
                            result_outbox.as_ref(),
                            &command,
                            WorkflowEffectStatus::Failed,
                            None,
                            Some(error.to_string()),
                        )
                        .await?;
                        broker
                            .ack_effect(&consumer, delivery.delivery_id)
                            .await
                            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
                        return Ok(());
                    }
                };
                let reference = workspace.reference(replay.workspace_commit.as_deref());
                let output = output_with_workspace(recorded.output_json, reference);
                if let EffectResultKind::Status { output: target, .. } = &mut replay.kind {
                    *target = Some(output);
                }
            }
            replay.event_id =
                stable_event_id(command.effect_id, &format!("terminal:{}", command.attempt));
            publish_result(broker.as_ref(), result_outbox.as_ref(), &mut replay, true).await?;
            broker
                .ack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
            return Ok(());
        }
        Ok(IdempotencyClaim::Held { owner_effect_id }) => {
            warn!(effect_id = %command.effect_id, owner = %owner_effect_id, "provider effect idempotency key is held elsewhere; returning delivery");
            broker
                .nack_effect(&consumer, delivery.delivery_id)
                .await
                .map_err(|error| crate::broker::broker_error("nack_effect", error))?;
            return Ok(());
        }
        Ok(IdempotencyClaim::Acquired) => true,
        Err(error) => {
            // Provider-native idempotency still receives the frozen key below. The reservation is
            // an additional crash-window guard, so an API outage must not make the worker deadlock.
            warn!(effect_id = %command.effect_id, %error, "effect idempotency reservation unavailable; executing with provider key only");
            false
        }
    };
    let Some(effective_timeout) =
        remaining_action_timeout(configured_timeout, expires_at, chrono::Utc::now())
    else {
        if idempotency_acquired {
            let _ = api_client
                .release_idempotency_key(
                    &command.idempotency_key,
                    command.effect_id,
                    command.workflow_run_id,
                )
                .await;
        }
        warn!(effect_id = %command.effect_id, ?expires_at, "provider effect expired before provider invocation; skipping execution");
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    };
    action.timeout_seconds = effective_timeout;
    let provider_key = idempotency_key.as_ref().map(Value::key_text);
    crate::metrics::effect_received();
    let Some(mut registration) = in_flight.register(command.effect_id) else {
        broker
            .ack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
        return Ok(());
    };
    let token = registration.action.token.clone();
    let terminal_rx = registration.take_terminal();
    events.handle(crate::events::WorkerEvent::EffectStarted {
        workflow_run_id: command.workflow_run_id,
        effect_id: command.effect_id,
        provider: provider_name.clone(),
        function: function_name.clone(),
        attempt: i64::from(command.attempt),
    });
    let _in_flight_metric = crate::metrics::in_flight_guard();
    let output_sink = Arc::new(EffectOutputSink::new(
        command.clone(),
        broker.clone(),
        api_client.clone(),
        result_outbox.clone(),
        events.clone(),
        terminal_rx,
    ));
    let outcome = executor::execute_task(
        &providers,
        executor::TaskExecution {
            action,
            execution_id: command.effect_id,
            parameters: input,
            idempotency_key: provider_key,
            execution_profile: profile_lease.as_ref().map(|lease| lease.context.clone()),
            sink: Some(output_sink.clone()),
            token: token.clone(),
        },
    )
    .await;

    let execution = registration.finish();

    if execution.should_redeliver(outcome.status) {
        broker
            .nack_effect(&consumer, delivery.delivery_id)
            .await
            .map_err(|error| crate::broker::broker_error("nack_effect", error))?;
        return Ok(());
    }

    // Providers can report output live through the event sink or return collected chunks in their
    // terminal result (notably older plugins). Normalize both forms onto the same effect-output
    // channel so the host does not silently lose logs based on which provider ABI path was used.
    if let Some(result) = &outcome.execution_result {
        for chunk in &result.chunks {
            output_sink.emit(runinator_models::runs::ProviderExecutionEvent::Chunk {
                stream: chunk.stream.clone(),
                content: chunk.content.clone(),
            });
        }
    }
    output_sink.flush().await?;

    if let Some(result) = &outcome.execution_result {
        for (index, artifact) in result.artifacts.iter().enumerate() {
            let mut artifact = artifact.clone();
            output_sink
                .uploader
                .relocate_effect(&command, &mut artifact)
                .await;
            let mut event = EffectResult {
                workspace_commit: None,
                version: command.version,
                event_id: stable_event_id(command.effect_id, &format!("artifact:{index}")),
                effect_id: command.effect_id,
                workflow_run_id: command.workflow_run_id,
                continuation_id: command.continuation_id,
                attempt: command.attempt,
                ai_usage: None,
                kind: EffectResultKind::Artifact {
                    artifact: Value::encode(&artifact)?,
                },
                timestamp: chrono::Utc::now(),
                trace_id: command.trace_id,
                notification_delivery_id: command.notification_delivery_id,
            };
            publish_result(broker.as_ref(), result_outbox.as_ref(), &mut event, true).await?;
        }
    }
    let mut status = match outcome.status {
        RunStatus::Succeeded => WorkflowEffectStatus::Succeeded,
        RunStatus::TimedOut => WorkflowEffectStatus::TimedOut,
        RunStatus::Canceled => WorkflowEffectStatus::Canceled,
        _ => WorkflowEffectStatus::Failed,
    };
    let mut output = outcome
        .execution_result
        .as_ref()
        .and_then(|result| result.output_json.clone());
    let mut workspace_commit = None;
    let mut terminal_message = outcome.task_result.message.clone();
    if let Some(workspace) = &portable_workspace {
        if status == WorkflowEffectStatus::Succeeded {
            match workspace
                .save(&api_client, output.as_ref(), result_only_checkpoint)
                .await
            {
                Ok(commit) => workspace_commit = commit,
                Err(error) => {
                    status = WorkflowEffectStatus::Failed;
                    terminal_message = Some(error.to_string());
                }
            }
        }
        publish_workspace_phases(
            broker.as_ref(),
            result_outbox.as_ref(),
            &command,
            workspace.drain_phases(),
        )
        .await?;
        if status == WorkflowEffectStatus::Succeeded {
            let reference = workspace.reference(workspace_commit.as_ref());
            output = Some(output_with_workspace(output.take(), reference));
        }
    }
    if status == WorkflowEffectStatus::Succeeded {
        let recorded = IdempotentActionResult {
            workspace_commit: workspace_commit.clone(),
            success: true,
            output_json: output.clone(),
            message: outcome.task_result.message.clone(),
        };
        if let Ok(value) = Value::encode(&recorded) {
            let _ = api_client
                .complete_idempotency_key(
                    &command.idempotency_key,
                    command.effect_id,
                    command.workflow_run_id,
                    value,
                )
                .await;
        }
    } else {
        let _ = api_client
            .release_idempotency_key(
                &command.idempotency_key,
                command.effect_id,
                command.workflow_run_id,
            )
            .await;
    }
    let event_outcome = match status {
        WorkflowEffectStatus::Succeeded => crate::events::ActionOutcome::Succeeded,
        WorkflowEffectStatus::TimedOut => crate::events::ActionOutcome::TimedOut,
        WorkflowEffectStatus::Canceled => crate::events::ActionOutcome::Canceled,
        _ => crate::events::ActionOutcome::Failed,
    };
    let mut terminal = EffectResult::status(&command, status, output, terminal_message);
    terminal.ai_usage = output_sink.take_ai_usage();
    terminal.workspace_commit = workspace_commit.map(Box::new);
    terminal.event_id =
        stable_event_id(command.effect_id, &format!("terminal:{}", command.attempt));
    publish_result(broker.as_ref(), result_outbox.as_ref(), &mut terminal, true).await?;
    events.handle(crate::events::WorkerEvent::EffectFinished {
        workflow_run_id: command.workflow_run_id,
        effect_id: command.effect_id,
        provider: provider_name,
        function: function_name,
        outcome: event_outcome,
        duration_ms: outcome.task_result.duration_ms(),
        message: outcome.task_result.message.clone(),
    });
    crate::metrics::effect_completed(
        event_outcome.as_str(),
        outcome.task_result.duration_ms() as f64,
    );
    broker
        .ack_effect(&consumer, delivery.delivery_id)
        .await
        .map_err(|error| crate::broker::broker_error("ack_effect", error))?;
    Ok(())
}

fn output_with_workspace(output: Option<Value>, reference: Value) -> Value {
    let mut output: serde_json::Value = output.unwrap_or_default().into();
    if !output.is_object() {
        output = serde_json::json!({ "result": output });
    }
    if let Some(object) = output.as_object_mut() {
        object.insert("workspace".into(), reference.into());
    }
    Value::from(output)
}

async fn expose_workspace_path(
    workspace_affinity: Option<Value>,
) -> Result<Option<Value>, SendableError> {
    let Some(value) = workspace_affinity else {
        return Ok(None);
    };
    let affinity: WorkspaceAffinity = serde_json::from_value(value.into()).map_err(|error| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid workspace affinity: {error}"),
        )) as SendableError
    })?;
    validate_workspace_key(&affinity.local_key)?;
    let root = env::path("RUNINATOR_WORKSPACE_ROOT").unwrap_or_else(|| {
        runinator_platform::app_data::app_data_path("workspaces")
            .unwrap_or_else(|_| std::path::PathBuf::from(".runinator/workspaces"))
    });
    tokio::fs::create_dir_all(&root).await?;
    let canonical_root = tokio::fs::canonicalize(&root).await?;
    let workspace_path = canonical_root.join(&affinity.local_key);
    tokio::fs::create_dir_all(&workspace_path).await?;
    let workspace_path = tokio::fs::canonicalize(workspace_path).await?;
    if !workspace_path.starts_with(&canonical_root) {
        return Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "workspace key resolves outside the configured workspace root",
        )));
    }
    let mut exposed = serde_json::to_value(affinity)?;
    exposed
        .as_object_mut()
        .expect("workspace affinity serializes as an object")
        .insert(
            "resolved_path".into(),
            serde_json::Value::String(workspace_path.to_string_lossy().into_owned()),
        );
    Ok(Some(Value::from(exposed)))
}

fn validate_workspace_key(local_key: &str) -> Result<(), SendableError> {
    let path = std::path::Path::new(local_key);
    if local_key.trim().is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            !matches!(
                component,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
    {
        return Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workspace local key must be a safe relative path",
        )));
    }
    Ok(())
}

/// Bound a provider's local timeout by the broker command's remaining lifetime.
///
/// Whole seconds are intentional: when less than one second remains, starting an external side
/// effect is less useful than letting the already-armed engine deadline settle it.
fn remaining_action_timeout(
    configured_seconds: i64,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<i64> {
    let configured_seconds = configured_seconds.max(1);
    match expires_at {
        None => Some(configured_seconds),
        Some(expires_at) => {
            let remaining_seconds = (expires_at - now).num_seconds();
            (remaining_seconds >= 1).then_some(configured_seconds.min(remaining_seconds))
        }
    }
}

async fn publish_terminal(
    broker: &dyn Broker,
    outbox: &dyn crate::agent::outbox::ResultOutbox,
    command: &runinator_comm::EffectCommand,
    status: WorkflowEffectStatus,
    output: Option<Value>,
    message: Option<String>,
) -> Result<(), SendableError> {
    let mut result = EffectResult::status(command, status, output, message);
    result.event_id = stable_event_id(command.effect_id, &format!("terminal:{}", command.attempt));
    publish_result(broker, outbox, &mut result, true).await
}

async fn publish_workspace_phases(
    broker: &dyn Broker,
    outbox: &dyn crate::agent::outbox::ResultOutbox,
    command: &runinator_comm::EffectCommand,
    phases: Vec<runinator_models::workspaces::WorkspacePhaseEvent>,
) -> Result<(), SendableError> {
    for phase in phases {
        let boundary = format!("workspace-phase:{}:{}", command.attempt, phase.phase);
        let timestamp = phase.finished_at;
        let mut result = EffectResult {
            workspace_commit: None,
            version: command.version,
            event_id: stable_event_id(command.effect_id, &boundary),
            effect_id: command.effect_id,
            workflow_run_id: command.workflow_run_id,
            continuation_id: command.continuation_id,
            attempt: command.attempt,
            ai_usage: None,
            kind: EffectResultKind::Chunk {
                stream: runinator_models::workspaces::WORKSPACE_TIMELINE_STREAM.into(),
                content: serde_json::to_string(&phase)?,
            },
            timestamp,
            trace_id: command.trace_id,
            notification_delivery_id: command.notification_delivery_id,
        };
        publish_result(broker, outbox, &mut result, true).await?;
    }
    Ok(())
}

async fn publish_result(
    broker: &dyn Broker,
    outbox: &dyn crate::agent::outbox::ResultOutbox,
    result: &mut EffectResult,
    durable: bool,
) -> Result<(), SendableError> {
    let message = EffectResultMessage::deduplicated(result.clone());
    match broker.publish_effect_result(message.clone()).await {
        Ok(()) | Err(BrokerError::Duplicate(_)) => Ok(()),
        Err(error) if durable => outbox.append_effect(message).map_err(
            |outbox_error| -> SendableError {
                Box::new(std::io::Error::other(format!(
                    "effect result publish failed ({error}); durable outbox failed: {outbox_error}"
                )))
            },
        ),
        // Chunks are intentionally best effort and never cause a provider action to execute again.
        Err(error) => {
            warn!(%error, effect_id = %result.effect_id, "dropping workflow effect chunk after broker publish failure");
            Ok(())
        }
    }
}

fn stable_event_id(effect_id: Uuid, boundary: &str) -> Uuid {
    Uuid::new_v5(&effect_id, boundary.as_bytes())
}

#[cfg(test)]
#[path = "effect_worker_tests.rs"]
mod effect_worker_tests;

mod provider_effect_runtime;
pub(crate) use provider_effect_runtime::ProviderEffectRuntime;

mod provider_effect_context;
use provider_effect_context::ProviderEffectContext;

mod effect_output_sink;
use effect_output_sink::EffectOutputSink;

mod retained_ai_usage;
pub(super) use retained_ai_usage::RetainedAiUsage;
