//! Infrastructure-owned workflow VM effects.
//!
//! Provider workers and this host consume different executor classes. External interactions stay
//! registered by their durable effect receipt; automatic coordination executes here without
//! reconstructing graph-side execution state.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, TimeZone, Utc};
use runinator_broker_core::{Broker, EffectDelivery, EffectResultMessage, WakeMessage};
use runinator_comm::{EffectExecutor, EffectResult, WakeCommand};
use runinator_models::{
    server_settings::WakerSettings,
    workflow_vm::{WorkflowEffectRequest, WorkflowEffectStatus},
};
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, WorkflowVmStore},
};
use tokio::{sync::Notify, task::JoinSet};
use tracing::{info, warn};

const CONSUMER_ID: &str = "runinator-infrastructure-effects";

pub async fn run_infrastructure_effect_host<T: EngineStore + WorkflowVmStore + DefinitionStore>(
    db: Arc<T>,
    broker: Arc<dyn Broker>,
    shutdown: Arc<Notify>,
) {
    run_infrastructure_effect_host_inner(db, broker, None, shutdown).await;
}

pub(crate) async fn run_infrastructure_effect_host_with_settings<
    T: EngineStore + WorkflowVmStore + DefinitionStore,
>(
    db: Arc<T>,
    broker: Arc<dyn Broker>,
    settings: crate::settings::ServerSettingsHandle,
    shutdown: Arc<Notify>,
) {
    run_infrastructure_effect_host_inner(db, broker, Some(settings), shutdown).await;
}

async fn run_infrastructure_effect_host_inner<
    T: EngineStore + WorkflowVmStore + DefinitionStore,
>(
    db: Arc<T>,
    broker: Arc<dyn Broker>,
    settings: Option<crate::settings::ServerSettingsHandle>,
    shutdown: Arc<Notify>,
) {
    info!("workflow VM infrastructure effect host started");
    let mut tasks = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = shutdown.notified() => {
                tasks.shutdown().await;
                return;
            }
            Some(joined) = tasks.join_next(), if !tasks.is_empty() => {
                if let Err(err) = joined {
                    warn!(error = %err, "infrastructure effect task failed");
                }
            }
            received = broker.receive_infrastructure_effect(CONSUMER_ID), if tasks.len() < 64 => {
                match received {
                    Ok(delivery) => {
                        let broker = broker.clone();
                        let db = db.clone();
                        let waker_settings = settings
                            .as_ref()
                            .filter(|settings| settings.configured())
                            .map(|settings| settings.current().wakers);
                        let cipher = settings.as_ref().map(|settings| settings.cipher().clone())
                            .unwrap_or_else(SecretCipher::process_default);
                        tasks.spawn(async move {
                            handle_delivery(db, broker, delivery, waker_settings, cipher).await
                        });
                    }
                    Err(err) => {
                        warn!(error = %err, "failed to receive infrastructure effect");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            }
        }
    }
}

mod outcome;
use self::outcome::Outcome;

async fn handle_delivery<T: EngineStore + WorkflowVmStore + DefinitionStore>(
    db: Arc<T>,
    broker: Arc<dyn Broker>,
    delivery: EffectDelivery,
    waker_settings: Option<WakerSettings>,
    cipher: SecretCipher,
) {
    let acknowledged = match execute(db.as_ref(), &delivery, &cipher).await {
        Outcome::Settle(result) => match broker
            .publish_effect_result(EffectResultMessage::deduplicated(result))
            .await
        {
            Ok(()) | Err(runinator_broker_core::BrokerError::Duplicate(_)) => {
                broker.ack_effect(CONSUMER_ID, delivery.delivery_id).await
            }
            Err(err) => {
                warn!(error = %err, effect_id = %delivery.command.effect_id, "failed to publish infrastructure effect result");
                broker.nack_effect(CONSUMER_ID, delivery.delivery_id).await
            }
        },
        Outcome::Timer { due_at, result } => {
            let mut wake = WakeCommand::new(due_at, result, delivery.command.trace_id);
            if let Some(settings) = waker_settings {
                wake = wake.with_waker_settings(settings);
            }
            match broker
                .publish_wake(WakeMessage {
                    dedupe_key: Some(wake.dedupe_key()),
                    command: wake,
                    enqueued_at: chrono::Utc::now(),
                })
                .await
            {
                // a duplicate means this attempt's timer is already armed, which is exactly what
                // the dedupe key is for: a redelivered effect must not arm a second wake.
                Ok(()) | Err(runinator_broker_core::BrokerError::Duplicate(_)) => {
                    info!(
                        effect_id = %delivery.command.effect_id,
                        due_at = %due_at,
                        "armed a timer wake for an infrastructure effect",
                    );
                    broker.ack_effect(CONSUMER_ID, delivery.delivery_id).await
                }
                // nacking keeps the effect delivery as the durable record of the pending timer, so
                // a broker that refused the wake redelivers the effect instead of dropping it.
                Err(err) => {
                    warn!(error = %err, effect_id = %delivery.command.effect_id, "failed to arm the timer wake");
                    broker.nack_effect(CONSUMER_ID, delivery.delivery_id).await
                }
            }
        }
        Outcome::Registered => broker.ack_effect(CONSUMER_ID, delivery.delivery_id).await,
    };
    if let Err(err) = acknowledged {
        warn!(error = %err, effect_id = %delivery.command.effect_id, "failed to settle infrastructure effect delivery");
    }
}

/// Build the outcome for an effect that completes at `due_at` with a fixed result.
///
/// An already-due instant settles inline: routing it through the wake channel would add a hop for
/// no wait. Otherwise the result's timestamp is stamped at `due_at` rather than at relay time, so
/// a late or requeued wake records the settlement at the instant the effect actually completed.
fn at_instant(
    command: &runinator_comm::EffectCommand,
    due_at: DateTime<Utc>,
    status: WorkflowEffectStatus,
    output: Option<runinator_models::value::Value>,
    message: Option<String>,
) -> Outcome {
    let mut result = EffectResult::status(command, status, output, message);
    if due_at <= Utc::now() {
        return Outcome::Settle(result);
    }
    result.timestamp = due_at;
    Outcome::Timer { due_at, result }
}

/// `due_at` as unix seconds, saturating at the representable range.
fn instant_from_unix(due_at: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(due_at, 0)
        .single()
        .unwrap_or_else(Utc::now)
}

async fn execute<T: EngineStore + WorkflowVmStore + DefinitionStore>(
    db: &T,
    delivery: &EffectDelivery,
    cipher: &SecretCipher,
) -> Outcome {
    let command = &delivery.command;
    if command.executor != EffectExecutor::Infrastructure {
        return Outcome::Settle(failed(
            command,
            "provider effect reached infrastructure host",
        ));
    }
    if let Err(err) = command.ensure_supported() {
        return Outcome::Settle(failed(command, err.to_string()));
    }

    match &command.request {
        WorkflowEffectRequest::Timer { due_at } => at_instant(
            command,
            instant_from_unix(*due_at),
            WorkflowEffectStatus::Succeeded,
            None,
            None,
        ),
        // measured from the delivery's enqueue time, not from now, so a redelivered or delayed
        // effect never restarts its own clock.
        WorkflowEffectRequest::TimerDelay { seconds } => at_instant(
            command,
            delivery.enqueued_at + chrono::Duration::seconds(*seconds),
            WorkflowEffectStatus::Succeeded,
            None,
            None,
        ),
        WorkflowEffectRequest::ChildRun {
            workflow_id,
            workflow_revision,
            workflow_revision_digest,
            input,
            wait,
            run_name,
            ..
        } => Outcome::Settle(
            match execute_child_run(
                cipher,
                db,
                command,
                ChildRunRequest {
                    workflow_id: *workflow_id,
                    workflow_revision: *workflow_revision,
                    workflow_revision_digest: workflow_revision_digest.as_deref(),
                    input: input.clone(),
                    wait: *wait,
                    run_name: run_name.clone(),
                },
            )
            .await
            {
                Ok(result) => result,
                Err(error) => failed(command, error.to_string()),
            },
        ),
        WorkflowEffectRequest::AwaitRun {
            workflow,
            key,
            run_id,
            mode,
        } => Outcome::Settle(
            match execute_await_run(db, command, workflow, key.as_ref(), run_id.as_ref(), mode)
                .await
            {
                Ok(output) => EffectResult::status(
                    command,
                    WorkflowEffectStatus::Succeeded,
                    Some(output),
                    None,
                ),
                Err(error) => failed(command, error.to_string()),
            },
        ),
        WorkflowEffectRequest::Gate {
            kind: runinator_models::orchestration::GateKind::Condition,
            condition,
            poll_interval_seconds,
            deadline_seconds,
            continue_on_timeout,
            ..
        } => Outcome::Settle(
            match execute_condition_gate(
                db,
                command,
                condition,
                *poll_interval_seconds,
                *deadline_seconds,
                *continue_on_timeout,
            )
            .await
            {
                Ok(output) => EffectResult::status(
                    command,
                    WorkflowEffectStatus::Succeeded,
                    Some(output),
                    None,
                ),
                Err(error) => failed(command, error.to_string()),
            },
        ),
        // the approval is normally settled by an operator decision; this arms only its expiry. a
        // decision that lands first settles the effect, and the due wake is then rejected as a
        // stale settle of an already-terminal effect.
        WorkflowEffectRequest::Approval {
            expires_at: Some(expires_at),
            ..
        } => at_instant(
            command,
            instant_from_unix(*expires_at),
            WorkflowEffectStatus::TimedOut,
            None,
            Some("approval expired".into()),
        ),
        // a manual or external gate that nobody opens: this arms only the deadline, on the same
        // terms as the approval expiry above.
        WorkflowEffectRequest::Gate {
            deadline_seconds: Some(deadline),
            continue_on_timeout,
            ..
        } => at_instant(
            command,
            delivery.enqueued_at + chrono::Duration::seconds((*deadline).max(0)),
            if *continue_on_timeout {
                WorkflowEffectStatus::Succeeded
            } else {
                WorkflowEffectStatus::TimedOut
            },
            Some(runinator_models::json!({ "passed": false, "timed_out": true })),
            Some("gate deadline elapsed".into()),
        ),
        WorkflowEffectRequest::Action { .. } => Outcome::Settle(failed(
            command,
            "provider action reached infrastructure host",
        )),
        WorkflowEffectRequest::MutexAcquire { key } => {
            Outcome::Settle(execute_mutex(db, command, key, Duration::from_millis(250), None).await)
        }
        WorkflowEffectRequest::Coordination { kind, input } => {
            execute_coordination(db, delivery, kind, input).await
        }
        _ => Outcome::Registered,
    }
}

async fn scoped_coordination_name<T: EngineStore>(
    db: &T,
    workflow_run_id: uuid::Uuid,
    name: &str,
) -> String {
    match crate::repository::org_id_for_workflow_run(db, workflow_run_id).await {
        Some(org_id) => format!("organization:{org_id}:{name}"),
        None => format!("platform:{name}"),
    }
}

async fn execute_mutex<T: EngineStore + WorkflowVmStore>(
    db: &T,
    command: &runinator_comm::EffectCommand,
    key: &str,
    poll_interval: Duration,
    deadline: Option<DateTime<Utc>>,
) -> EffectResult {
    let scoped_key = scoped_coordination_name(db, command.workflow_run_id, key).await;
    loop {
        if deadline.is_some_and(|deadline| Utc::now() >= deadline) {
            return EffectResult::status(
                command,
                WorkflowEffectStatus::TimedOut,
                None,
                Some(format!("mutex '{key}' was not acquired before its timeout")),
            );
        }
        match db
            .claim_workflow_vm_mutex(
                scoped_key.clone(),
                command.workflow_run_id,
                command.continuation_id,
                chrono::Utc::now().timestamp(),
            )
            .await
        {
            Ok(true) => {
                return EffectResult::status(
                    command,
                    WorkflowEffectStatus::Succeeded,
                    Some(runinator_models::json!({ "key": key, "acquired": true })),
                    None,
                );
            }
            Ok(false) => tokio::time::sleep(poll_interval).await,
            Err(error) => return failed(command, error.to_string()),
        }
    }
}

async fn execute_coordination<T: EngineStore + WorkflowVmStore>(
    db: &T,
    delivery: &EffectDelivery,
    kind: &str,
    input: &runinator_models::value::Value,
) -> Outcome {
    let command = &delivery.command;
    let output = match kind {
        "audit" => {
            db.record_audit_log(runinator_models::json!({
                "workflow_run_id": command.workflow_run_id,
                "continuation_id": command.continuation_id,
                "effect_id": command.effect_id,
                "payload": input,
            }))
            .await
        }
        "checkpoint" => {
            db.create_automation_record(
                "workflow_checkpoint".into(),
                runinator_models::json!({
                    "workflow_run_id": command.workflow_run_id,
                    "continuation_id": command.continuation_id,
                    "effect_id": command.effect_id,
                    "payload": input,
                    "captured_at": chrono::Utc::now().timestamp(),
                }),
            )
            .await
        }
        "mutex" => {
            let key = input
                .get("name")
                .and_then(runinator_models::value::Value::as_str)
                .unwrap_or("default");
            let scoped_key = scoped_coordination_name(db, command.workflow_run_id, key).await;
            if input
                .get("release")
                .and_then(runinator_models::value::Value::as_bool)
                .unwrap_or(false)
            {
                return Outcome::Settle(
                    match db
                        .release_workflow_vm_mutex(
                            scoped_key,
                            command.workflow_run_id,
                            command.continuation_id,
                            chrono::Utc::now().timestamp(),
                        )
                        .await
                    {
                        Ok(()) => EffectResult::status(
                            command,
                            WorkflowEffectStatus::Succeeded,
                            Some(runinator_models::json!({ "key": key, "released": true })),
                            None,
                        ),
                        Err(error) => failed(command, error.to_string()),
                    },
                );
            }
            let poll_interval = input
                .get("poll_interval_seconds")
                .and_then(runinator_models::value::Value::as_i64)
                .filter(|seconds| *seconds > 0)
                .map(|seconds| Duration::from_secs(seconds as u64))
                .unwrap_or_else(|| Duration::from_millis(250));
            let deadline = input
                .get("timeout_seconds")
                .and_then(runinator_models::value::Value::as_i64)
                .filter(|seconds| *seconds > 0)
                .map(|seconds| delivery.enqueued_at + chrono::Duration::seconds(seconds));
            return Outcome::Settle(execute_mutex(db, command, key, poll_interval, deadline).await);
        }
        "debounce" => {
            let seconds = input
                .get("delay_seconds")
                .and_then(runinator_models::value::Value::as_i64)
                .unwrap_or(30)
                .max(0);
            return at_instant(
                command,
                delivery.enqueued_at + chrono::Duration::seconds(seconds),
                WorkflowEffectStatus::Succeeded,
                Some(runinator_models::json!({ "elapsed": true, "delay_seconds": seconds })),
                None,
            );
        }
        "cooldown" => {
            let name = input
                .get("name")
                .and_then(runinator_models::value::Value::as_str)
                .unwrap_or("default");
            let scoped_name = scoped_coordination_name(db, command.workflow_run_id, name).await;
            let window = input
                .get("window_seconds")
                .and_then(runinator_models::value::Value::as_i64)
                .unwrap_or(60);
            return Outcome::Settle(
                match db
                    .claim_cooldown(scoped_name, window, chrono::Utc::now().timestamp())
                    .await
                {
                    Ok(remaining) => EffectResult::status(
                        command,
                        WorkflowEffectStatus::Succeeded,
                        Some(runinator_models::json!({
                            "name": name,
                            "skipped": remaining.is_some(),
                            "remaining_seconds": remaining.unwrap_or(0),
                        })),
                        None,
                    ),
                    Err(error) => failed(command, error.to_string()),
                },
            );
        }
        // These coordination points are deliberately settled by their external producer through
        // the effect settlement endpoint; the receipt is their durable registration.
        "collect" => return Outcome::Registered,
        "barrier" => return Outcome::Settle(execute_barrier(db, command, input).await),
        "throttle" | "circuit_breaker" => {
            return Outcome::Settle(execute_record_coordination(db, command, kind, input).await);
        }
        unsupported => {
            return Outcome::Settle(failed(
                command,
                format!("unsupported infrastructure coordination effect '{unsupported}'"),
            ));
        }
    };
    Outcome::Settle(match output {
        Ok(record) => {
            EffectResult::status(command, WorkflowEffectStatus::Succeeded, Some(record), None)
        }
        Err(error) => failed(command, error.to_string()),
    })
}

async fn execute_barrier<T: EngineStore + WorkflowVmStore>(
    db: &T,
    command: &runinator_comm::EffectCommand,
    input: &runinator_models::value::Value,
) -> EffectResult {
    let authored_name = input
        .get("name")
        .and_then(runinator_models::value::Value::as_str)
        .unwrap_or("default");
    let name = scoped_coordination_name(db, command.workflow_run_id, authored_name).await;
    let expected = input
        .get("count")
        .and_then(runinator_models::value::Value::as_i64)
        .unwrap_or(1)
        .max(1) as usize;
    let record_type = "workflow_barrier".to_string();
    let mut registered = false;
    loop {
        let records = match db
            .fetch_automation_records(record_type.clone(), None, None)
            .await
        {
            Ok(records) => records,
            Err(error) => return failed(command, error.to_string()),
        };
        let existing = records.into_iter().find(|record| {
            record
                .get("name")
                .and_then(runinator_models::value::Value::as_str)
                == Some(name.as_str())
        });
        let mut arrivals = existing
            .as_ref()
            .and_then(|record| record.get("arrivals"))
            .and_then(runinator_models::value::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let run = runinator_models::value::Value::String(command.workflow_run_id.to_string());
        if !registered && !arrivals.contains(&run) {
            arrivals.push(run);
            let record = runinator_models::json!({
                "name": name,
                "expected_count": expected,
                "arrivals": arrivals,
            });
            let stored = if let Some(id) = existing
                .as_ref()
                .and_then(|record| record.get("id"))
                .and_then(runinator_models::value::Value::as_str)
                .and_then(|id| id.parse().ok())
            {
                db.update_automation_record(record_type.clone(), id, record)
                    .await
            } else {
                db.create_automation_record(record_type.clone(), record)
                    .await
            };
            if let Err(error) = stored {
                return failed(command, error.to_string());
            }
            registered = true;
        }
        if arrivals.len() >= expected {
            return EffectResult::status(
                command,
                WorkflowEffectStatus::Succeeded,
                Some(runinator_models::json!({
                    "name": authored_name,
                    "arrivals": arrivals,
                    "count": arrivals.len(),
                })),
                None,
            );
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn execute_record_coordination<T: EngineStore + WorkflowVmStore>(
    db: &T,
    command: &runinator_comm::EffectCommand,
    kind: &str,
    input: &runinator_models::value::Value,
) -> EffectResult {
    let record_type = format!("workflow_{kind}");
    let authored_name = input
        .get("name")
        .and_then(runinator_models::value::Value::as_str)
        .unwrap_or("default");
    let name = scoped_coordination_name(db, command.workflow_run_id, authored_name).await;
    if kind == "circuit_breaker" {
        let records = match db
            .fetch_automation_records(record_type.clone(), None, None)
            .await
        {
            Ok(records) => records,
            Err(error) => return failed(command, error.to_string()),
        };
        let existing = records.into_iter().find(|record| {
            record
                .get("name")
                .and_then(runinator_models::value::Value::as_str)
                == Some(name.as_str())
        });
        let now = chrono::Utc::now().timestamp();
        let open = existing.as_ref().is_some_and(|record| {
            record
                .get("circuit_state")
                .and_then(runinator_models::value::Value::as_str)
                == Some("open")
                && now
                    - record
                        .get("last_tripped_at")
                        .and_then(runinator_models::value::Value::as_i64)
                        .unwrap_or(0)
                    < input
                        .get("cooldown_seconds")
                        .and_then(runinator_models::value::Value::as_i64)
                        .unwrap_or(120)
        });
        return EffectResult::status(
            command,
            WorkflowEffectStatus::Succeeded,
            Some(runinator_models::json!({ "name": authored_name, "open": open })),
            None,
        );
    }
    let max = input
        .get("max_per_window")
        .and_then(runinator_models::value::Value::as_i64)
        .unwrap_or(10);
    let window = input
        .get("window_seconds")
        .and_then(runinator_models::value::Value::as_i64)
        .unwrap_or(60);
    loop {
        let records = match db
            .fetch_automation_records(record_type.clone(), None, None)
            .await
        {
            Ok(records) => records,
            Err(error) => return failed(command, error.to_string()),
        };
        let existing = records.into_iter().find(|record| {
            record
                .get("name")
                .and_then(runinator_models::value::Value::as_str)
                == Some(name.as_str())
        });
        let now = chrono::Utc::now().timestamp();
        let used = existing
            .as_ref()
            .filter(|record| {
                now - record
                    .get("window_start")
                    .and_then(runinator_models::value::Value::as_i64)
                    .unwrap_or(0)
                    < window
            })
            .and_then(|record| record.get("tokens_used"))
            .and_then(runinator_models::value::Value::as_i64)
            .unwrap_or(0);
        if used < max {
            let record = runinator_models::json!({
                "name": name,
                "tokens_used": used + 1,
                "window_start": existing.as_ref().and_then(|record| record.get("window_start")).and_then(runinator_models::value::Value::as_i64).filter(|start| now - *start < window).unwrap_or(now),
                "max_per_window": max,
                "window_seconds": window,
            });
            let stored = if let Some(id) = existing
                .as_ref()
                .and_then(|record| record.get("id"))
                .and_then(runinator_models::value::Value::as_str)
                .and_then(|id| id.parse().ok())
            {
                db.update_automation_record(record_type.clone(), id, record)
                    .await
            } else {
                db.create_automation_record(record_type.clone(), record)
                    .await
            };
            return match stored {
                Ok(mut record) => {
                    if let Some(record) = record.as_object_mut() {
                        record.insert("name".into(), authored_name.into());
                    }
                    EffectResult::status(
                        command,
                        WorkflowEffectStatus::Succeeded,
                        Some(record),
                        None,
                    )
                }
                Err(error) => failed(command, error.to_string()),
            };
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn execute_condition_gate<T: EngineStore + WorkflowVmStore>(
    db: &T,
    command: &runinator_comm::EffectCommand,
    condition: &runinator_models::workflows::WorkflowCondition,
    poll_interval_seconds: i64,
    deadline_seconds: Option<i64>,
    continue_on_timeout: bool,
) -> Result<runinator_models::value::Value, runinator_platform::errors::SendableError> {
    let started = chrono::Utc::now().timestamp();
    loop {
        let continuation = db
            .fetch_workflow_continuation(command.continuation_id)
            .await?
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "gate continuation disappeared",
                )
            })?;
        let context = runinator_models::value::Value::encode(&continuation.locals)?;
        if runinator_workflows::evaluate_workflow_condition(condition, &context)
            .map_err(|error| -> runinator_platform::errors::SendableError { Box::new(error) })?
        {
            return Ok(runinator_models::json!({ "passed": true }));
        }
        if deadline_seconds
            .is_some_and(|deadline| chrono::Utc::now().timestamp() - started >= deadline)
        {
            if continue_on_timeout {
                return Ok(runinator_models::json!({ "passed": false, "timed_out": true }));
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "condition gate timed out",
            )
            .into());
        }
        tokio::time::sleep(Duration::from_secs(poll_interval_seconds.max(1) as u64)).await;
    }
}
struct ChildRunRequest<'a> {
    workflow_id: uuid::Uuid,
    workflow_revision: Option<i64>,
    workflow_revision_digest: Option<&'a str>,
    input: runinator_models::value::Value,
    wait: bool,
    run_name: Option<runinator_models::value::Value>,
}

async fn execute_child_run<T: EngineStore + WorkflowVmStore + DefinitionStore>(
    cipher: &SecretCipher,
    db: &T,
    command: &runinator_comm::EffectCommand,
    request: ChildRunRequest<'_>,
) -> Result<EffectResult, runinator_platform::errors::SendableError> {
    let ChildRunRequest {
        workflow_id,
        workflow_revision,
        workflow_revision_digest,
        input,
        wait,
        run_name,
    } = request;
    let workflow = if let (Some(revision), Some(digest)) =
        (workflow_revision, workflow_revision_digest)
    {
        Some(
            crate::repository::support::fetch_workflow_revision_snapshot(
                db,
                workflow_id,
                revision,
                digest,
            )
            .await?,
        )
    } else if workflow_revision.is_some() || workflow_revision_digest.is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "child workflow revision pins require id, revision, and digest",
        )
        .into());
    } else {
        db.fetch_workflow(workflow_id).await?
    }
    .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "child workflow not found"))?;
    let workflow_id = workflow.id.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "child workflow has no id")
    })?;
    let name = run_name.and_then(|value| match value {
        runinator_models::value::Value::String(value) => Some(value),
        _ => None,
    });
    let child = crate::repository::create_workflow_vm_run_with_cipher(
        cipher,
        db,
        crate::repository::WorkflowVmRunRequest {
            requested_run_id: None,
            workflow_id,
            workflow_snapshot: workflow,
            parameters: input,
            debug: false,
            name,
            provenance: runinator_models::replicas::WorkflowRunProvenance::default(),
            pipeline_run_id: None,
            start_node_id: None,
        },
    )
    .await?;
    if !wait {
        // Fire-and-forget only reports that the child was launched; the effect succeeds as soon as
        // the run exists, regardless of how the child later ends.
        return Ok(EffectResult::status(
            command,
            WorkflowEffectStatus::Succeeded,
            Some(runinator_models::json!({ "run_id": child.id, "status": child.status.as_str() })),
            None,
        ));
    }
    loop {
        let current = db.fetch_workflow_run(child.id).await?.ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "child workflow run disappeared",
            )
        })?;
        if current.status.is_terminal() {
            let output = runinator_models::json!({
                "run_id": current.id,
                "status": current.status.as_str(),
                "message": current.message,
            });
            // A `wait` subflow is a synchronous child with a return path: the child's terminal
            // status *is* this step's outcome. A failed/timed-out/canceled child must fail the
            // subflow step so the graph takes its `on_failure`/`on_timeout` edge (or propagates to
            // fail the caller) rather than silently continuing down the success edge.
            let status = child_terminal_effect_status(current.status);
            let message = (status != WorkflowEffectStatus::Succeeded).then(|| {
                let detail = current
                    .message
                    .as_deref()
                    .map(|detail| format!(": {detail}"))
                    .unwrap_or_default();
                format!(
                    "child workflow run {} {}{detail}",
                    current.id,
                    current.status.as_str()
                )
            });
            return Ok(EffectResult::status(command, status, Some(output), message));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Map a child run's terminal [`WorkflowStatus`] to the subflow effect's settlement status so the
/// caller's graph routes on the child's real outcome. A non-terminal status never reaches this
/// (the caller guards on [`WorkflowStatus::is_terminal`]); treat it defensively as success.
fn child_terminal_effect_status(
    status: runinator_models::workflows::WorkflowStatus,
) -> WorkflowEffectStatus {
    use runinator_models::workflows::WorkflowStatus;
    match status {
        WorkflowStatus::Failed => WorkflowEffectStatus::Failed,
        WorkflowStatus::TimedOut => WorkflowEffectStatus::TimedOut,
        WorkflowStatus::Canceled => WorkflowEffectStatus::Canceled,
        _ => WorkflowEffectStatus::Succeeded,
    }
}

async fn execute_await_run<T: EngineStore + WorkflowVmStore>(
    db: &T,
    command: &runinator_comm::EffectCommand,
    workflow_name: &str,
    key: Option<&runinator_models::value::Value>,
    run_id: Option<&runinator_models::value::Value>,
    mode: &str,
) -> Result<runinator_models::value::Value, runinator_platform::errors::SendableError> {
    let workflow = db
        .fetch_workflow_by_name(workflow_name.to_string())
        .await?
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "await workflow not found")
        })?;
    let workflow_id = workflow.id.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "await workflow has no id")
    })?;
    let exact_id = run_id.and_then(value_uuid);
    let correlation = key.and_then(value_string);
    loop {
        let mut matched = db
            .fetch_workflow_runs_for_workflow(workflow_id)
            .await?
            .into_iter()
            .filter(|run| run.id != command.workflow_run_id)
            .filter(|run| exact_id.is_none_or(|id| run.id == id))
            .filter(|run| {
                correlation
                    .as_deref()
                    .is_none_or(|key| run.correlation_key.as_deref() == Some(key))
            })
            .collect::<Vec<_>>();
        matched.sort_by_key(|run| run.created_at);
        let satisfied = if mode == "any" {
            matched.iter().any(|run| run.status.is_terminal())
        } else {
            !matched.is_empty() && matched.iter().all(|run| run.status.is_terminal())
        };
        if satisfied {
            return Ok(runinator_models::json!({
                "run_ids": matched.iter().map(|run| run.id).collect::<Vec<_>>(),
                "statuses": matched.iter().map(|run| run.status.as_str()).collect::<Vec<_>>(),
            }));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

fn value_uuid(value: &runinator_models::value::Value) -> Option<uuid::Uuid> {
    value_string(value)?.parse().ok()
}

fn value_string(value: &runinator_models::value::Value) -> Option<String> {
    match value {
        runinator_models::value::Value::String(value) => Some(value.clone()),
        _ => None,
    }
}

fn failed(command: &runinator_comm::EffectCommand, message: impl Into<String>) -> EffectResult {
    EffectResult::status(
        command,
        WorkflowEffectStatus::Failed,
        None,
        Some(message.into()),
    )
}

#[cfg(test)]
#[path = "infrastructure_effect_host_tests.rs"]
mod tests;
