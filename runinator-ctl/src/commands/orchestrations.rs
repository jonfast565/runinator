use super::*;

use runinator_models::orchestration::{OrchestrationBinding, OrchestrationEventReduction};

use runinator_ctl_core::cli::{
    OrchestrationAdapterCommands, OrchestrationCommands, OrchestrationDebugCommands,
    OrchestrationOperationCommands,
};

const WATCH_INTERVAL_MINIMUM: u64 = 1;

pub(super) async fn orchestrations(
    client: &Client,
    command: &OrchestrationCommands,
    json_output: bool,
) -> Result<()> {
    match command {
        OrchestrationCommands::List {
            status,
            pipeline_id,
            adapter_id,
            scope,
            correlation,
            limit,
        } => {
            let bindings = client
                .fetch_orchestrations_filtered(OrchestrationListQuery {
                    status: status.as_deref(),
                    pipeline_id: *pipeline_id,
                    adapter_id: *adapter_id,
                    scope: scope.as_deref(),
                    correlation_key: correlation.as_deref(),
                    limit: Some(*limit),
                    scope_prefix: None,
                })
                .await?;
            if json_output {
                return output::json(&bindings);
            }
            print_bindings(&bindings);
            Ok(())
        }
        OrchestrationCommands::Show { id } => {
            let binding = client.fetch_orchestration(*id).await?;
            if json_output {
                return output::json(&binding);
            }
            print_binding(&binding);
            Ok(())
        }
        OrchestrationCommands::Timeline { id } => {
            let events = client.fetch_orchestration_events(*id).await?;
            if json_output {
                return output::json(&events);
            }
            print_timeline(&events);
            Ok(())
        }
        OrchestrationCommands::Epochs { id } => {
            print_serializable(&client.fetch_orchestration_epochs(*id).await?, json_output)
        }
        OrchestrationCommands::Commands { id } => print_serializable(
            &client.fetch_orchestration_commands(*id).await?,
            json_output,
        ),
        OrchestrationCommands::Evidence { id } => print_serializable(
            &client.fetch_orchestration_evidence(*id).await?,
            json_output,
        ),
        OrchestrationCommands::Workspaces { id } => print_serializable(
            &client.fetch_orchestration_workspaces(*id).await?,
            json_output,
        ),
        OrchestrationCommands::Operations { command } => {
            let value = match command {
                OrchestrationOperationCommands::List { id } => {
                    client.fetch_orchestration_operations(*id).await?
                }
                OrchestrationOperationCommands::Resolve {
                    id,
                    operation_id,
                    resolution,
                    reason,
                    receipt,
                } => {
                    let receipt = receipt.as_deref().map(params::load_json_file).transpose()?;
                    client
                        .resolve_orchestration_operation(
                            *id,
                            *operation_id,
                            resolution.as_str(),
                            reason,
                            receipt,
                        )
                        .await?
                }
            };
            print_value(&value, json_output)
        }
        OrchestrationCommands::Debug { command } => {
            let value = match command {
                OrchestrationDebugCommands::Show { pipeline } => {
                    client.fetch_orchestration_debug(*pipeline).await?
                }
                OrchestrationDebugCommands::Pause { pipeline } => {
                    client.set_orchestration_debug(*pipeline, true, 0).await?
                }
                OrchestrationDebugCommands::Resume { pipeline } => {
                    client.set_orchestration_debug(*pipeline, false, 0).await?
                }
                OrchestrationDebugCommands::Step { pipeline } => {
                    client.set_orchestration_debug(*pipeline, true, 1).await?
                }
            };
            print_value(&value, json_output)
        }
        OrchestrationCommands::Watch { id, interval } => {
            let interval = Duration::from_secs((*interval).max(WATCH_INTERVAL_MINIMUM));
            loop {
                let binding = client.fetch_orchestration(*id).await?;
                if json_output {
                    output::json(&binding)?;
                } else {
                    print_binding(&binding);
                }
                if binding.status.is_terminal() {
                    return Ok(());
                }
                time::sleep(interval).await;
            }
        }
        OrchestrationCommands::Intent {
            id,
            name,
            reason,
            payload,
            idempotency_key,
        } => {
            let payload = match payload {
                Some(path) => serde_json::from_slice(&fs::read(path)?)?,
                None => json!({}),
            };
            let key = idempotency_key
                .clone()
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            let response = client
                .send_orchestration_intent(*id, name, payload, reason, &key)
                .await?;
            if json_output {
                return output::json(&response);
            }
            println!("accepted intent {name} for orchestration {id} [{key}]");
            Ok(())
        }
        OrchestrationCommands::Requeue {
            id,
            reason,
            idempotency_key,
        } => {
            let key = idempotency_key
                .clone()
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            let binding = client.requeue_orchestration(*id, reason, &key).await?;
            if json_output {
                return output::json(&binding);
            }
            println!(
                "requeued orchestration {} as generation {} ({})",
                binding.id, binding.generation, key
            );
            Ok(())
        }
        OrchestrationCommands::Aliases { id } => {
            let aliases = client.fetch_orchestration_aliases(*id).await?;
            if json_output {
                return output::json(&aliases);
            }
            let rows = aliases
                .into_iter()
                .map(|alias| {
                    vec![
                        alias.id.to_string(),
                        alias.source,
                        alias.scope,
                        alias.correlation_key,
                        alias.generation.to_string(),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &["ID", "SOURCE", "SCOPE", "CORRELATION", "GENERATION"],
                    &rows,
                )
            );
            Ok(())
        }
        OrchestrationCommands::AddAlias {
            id,
            source,
            scope,
            correlation,
        } => {
            let alias = client
                .add_orchestration_alias(*id, source, scope, correlation)
                .await?;
            if json_output {
                return output::json(&alias);
            }
            println!(
                "added alias {}/{} ({}) to orchestration {}",
                alias.scope, alias.correlation_key, alias.source, alias.binding_id
            );
            Ok(())
        }
        OrchestrationCommands::RemoveAlias { id, alias_id } => {
            let response = client.delete_orchestration_alias(*id, *alias_id).await?;
            if json_output {
                return output::json(&response);
            }
            println!("{}", response.message);
            Ok(())
        }
        OrchestrationCommands::Adapters { command } => {
            orchestration_adapters(client, command, json_output).await
        }
    }
}

async fn orchestration_adapters(
    client: &Client,
    command: &OrchestrationAdapterCommands,
    json_output: bool,
) -> Result<()> {
    match command {
        OrchestrationAdapterCommands::Kinds => {
            let kinds = client.fetch_orchestration_adapter_kinds().await?;
            if json_output {
                return output::json(&kinds);
            }
            let rows = kinds
                .into_iter()
                .map(|entry| {
                    vec![
                        entry.metadata.kind,
                        entry.metadata.version,
                        entry.metadata.display_name,
                        entry.origin,
                        entry.healthy.to_string(),
                        entry.error.unwrap_or_default(),
                        entry.metadata.capabilities.join(","),
                        entry.metadata.event_names.join(","),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &[
                        "KIND",
                        "VERSION",
                        "NAME",
                        "ORIGIN",
                        "HEALTHY",
                        "ERROR",
                        "CAPABILITIES",
                        "EVENTS",
                    ],
                    &rows
                )
            );
            Ok(())
        }
        OrchestrationAdapterCommands::List => {
            let adapters = client.fetch_orchestration_adapters().await?;
            if json_output {
                return output::json(&adapters);
            }
            let rows = adapters
                .into_iter()
                .map(|adapter| {
                    vec![
                        adapter.id.to_string(),
                        adapter.name,
                        adapter.kind,
                        adapter.current_revision.to_string(),
                        adapter.enabled.to_string(),
                        adapter.endpoint_identity,
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &["ID", "NAME", "KIND", "REVISION", "ENABLED", "ENDPOINT"],
                    &rows,
                )
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Summaries => {
            let value = client.fetch_orchestration_adapter_summaries().await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::Health => {
            let value = client.fetch_orchestration_adapter_health().await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::Show { id } => {
            let adapter = client.fetch_orchestration_adapter(*id).await?;
            let revisions = client.fetch_orchestration_adapter_revisions(*id).await?;
            if json_output {
                return output::json(&json!({ "adapter": adapter, "revisions": revisions }));
            }
            print!("{}", runinator_platform::formatting::value_table(&adapter)?);
            print!(
                "{}",
                runinator_platform::formatting::value_table(&revisions)?
            );
            Ok(())
        }
        OrchestrationAdapterCommands::PollStatus { id } => {
            let status = client.fetch_orchestration_adapter_poll_status(*id).await?;
            if json_output {
                return output::json(&status);
            }
            // a profile-backed adapter that no worker can serve reports no error of its own: the
            // dispatch simply never runs. `worker_diagnostic` is the only account of that, so it
            // takes the error cell rather than staying behind `--json`, which is where an operator
            // reads a stalled adapter as unexplained silence.
            let workers = if status.required_labels.is_empty() {
                "-".to_owned()
            } else {
                let selector = status
                    .required_labels
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{} live for {selector}", status.matching_worker_count)
            };
            let diagnosis = status
                .last_error
                .or(status.worker_diagnostic)
                .unwrap_or_else(|| "-".into());
            let rows = vec![vec![
                status.adapter_id.to_string(),
                status.revision.to_string(),
                status.next_poll_at.to_rfc3339(),
                status
                    .last_attempt_at
                    .map(|value| value.to_rfc3339())
                    .unwrap_or_else(|| "-".into()),
                status
                    .last_success_at
                    .map(|value| value.to_rfc3339())
                    .unwrap_or_else(|| "-".into()),
                workers,
                diagnosis,
                status.checkpoint.to_string(),
            ]];
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &[
                        "ADAPTER",
                        "REVISION",
                        "NEXT POLL",
                        "LAST ATTEMPT",
                        "LAST SUCCESS",
                        "WORKERS",
                        "LAST ERROR",
                        "CHECKPOINT",
                    ],
                    &rows,
                )
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Deliveries { id } => {
            let deliveries = client.fetch_orchestration_adapter_deliveries(*id).await?;
            if json_output {
                return output::json(&deliveries);
            }
            let rows = deliveries
                .into_iter()
                .map(|delivery| {
                    vec![
                        delivery.id.to_string(),
                        delivery.state,
                        delivery
                            .attempt_id
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "-".into()),
                        delivery.approved.to_string(),
                        delivery
                            .event
                            .as_ref()
                            .map(|event| event.event_type.clone())
                            .unwrap_or_else(|| "-".into()),
                        delivery.error.unwrap_or_else(|| "-".into()),
                        delivery.received_at.to_rfc3339(),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &[
                        "DELIVERY", "STATE", "ATTEMPT", "APPROVED", "EVENT", "ERROR", "RECEIVED",
                    ],
                    &rows,
                )
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Delivery { id, delivery_id } => {
            let delivery = client
                .fetch_orchestration_adapter_delivery(*id, *delivery_id)
                .await?;
            if json_output {
                return output::json(&delivery);
            }
            print!(
                "{}",
                runinator_platform::formatting::value_table(&delivery)?
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Attempts { id } => {
            let attempts = client.fetch_orchestration_adapter_attempts(*id).await?;
            if json_output {
                return output::json(&attempts);
            }
            let rows = attempts
                .into_iter()
                .map(|attempt| {
                    vec![
                        attempt.id.to_string(),
                        attempt.adapter_revision.to_string(),
                        attempt.state,
                        attempt.dry_run.to_string(),
                        attempt.error.unwrap_or_else(|| "-".into()),
                        attempt.created_at.to_rfc3339(),
                        attempt.updated_at.to_rfc3339(),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &[
                        "ATTEMPT", "REVISION", "STATE", "DRY RUN", "ERROR", "CREATED", "UPDATED",
                    ],
                    &rows,
                )
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Inspection { id } => {
            let inspection = client.fetch_orchestration_adapter_inspection(*id).await?;
            if json_output {
                return output::json(&inspection);
            }
            print!(
                "{}",
                runinator_platform::formatting::value_table(&inspection)?
            );
            Ok(())
        }
        OrchestrationAdapterCommands::InspectionSet { id, mode } => {
            let value = client
                .set_orchestration_adapter_inspection(*id, mode.as_str())
                .await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::DeliveryDecide {
            id,
            delivery_id,
            decision,
        } => {
            let value = client
                .decide_orchestration_adapter_delivery(*id, *delivery_id, decision.as_str())
                .await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::Release { id } => {
            let value = client.release_orchestration_adapter_deliveries(*id).await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::Apply { file, id } => {
            let definition: Value = serde_json::from_slice(&fs::read(file)?)?;
            let adapter = client.apply_orchestration_adapter(*id, &definition).await?;
            if json_output {
                return output::json(&adapter);
            }
            println!(
                "applied adapter {} ({}) revision {}",
                adapter.name, adapter.id, adapter.current_revision
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Validate { file } => {
            let draft = params::load_json_file(file)?;
            let value = client.validate_orchestration_adapter_draft(&draft).await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::TestDraft { file, request } => {
            let draft = params::load_json_file(file)?;
            let request = params::load_json_file(request)?;
            let headers = request.get("headers").cloned().unwrap_or_else(|| json!({}));
            let body_base64 = request
                .get("body_base64")
                .and_then(Value::as_str)
                .ok_or_else(|| err("draft test request requires body_base64"))?;
            let value = client
                .test_orchestration_adapter_draft(draft, headers, body_base64)
                .await?;
            print_value(&value, json_output)
        }
        OrchestrationAdapterCommands::Test { id, file } => {
            let sample: Value = serde_json::from_slice(&fs::read(file)?)?;
            let result = client.test_orchestration_adapter(*id, &sample).await?;
            output::json(&result)
        }
        OrchestrationAdapterCommands::Delete { id } => {
            let result = client.delete_orchestration_adapter(*id).await?;
            if json_output {
                return output::json(&result);
            }
            println!("{}", result.message);
            Ok(())
        }
        OrchestrationAdapterCommands::Enable { id }
        | OrchestrationAdapterCommands::Disable { id } => {
            let enabled = matches!(command, OrchestrationAdapterCommands::Enable { .. });
            let adapter = client
                .set_orchestration_adapter_enabled(*id, enabled)
                .await?;
            if json_output {
                return output::json(&adapter);
            }
            println!(
                "adapter {} {}",
                adapter.name,
                if adapter.enabled {
                    "enabled"
                } else {
                    "disabled"
                }
            );
            Ok(())
        }
        OrchestrationAdapterCommands::Reload => {
            let result = client.reload_orchestration_adapters().await?;
            output::json(&result)
        }
    }
}

fn print_bindings(bindings: &[OrchestrationBinding]) {
    let rows = bindings
        .iter()
        .map(|binding| {
            vec![
                binding.id.to_string(),
                binding.status.as_str().to_string(),
                binding.pipeline_id.to_string(),
                binding.scope.clone(),
                binding.correlation_key.clone(),
                binding.generation.to_string(),
                binding.current_epoch.to_string(),
                binding.current_phase.clone().unwrap_or_else(|| "-".into()),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(
            &[
                "ID",
                "STATUS",
                "PIPELINE",
                "SCOPE",
                "CORRELATION",
                "GEN",
                "EPOCH",
                "PHASE"
            ],
            &rows,
        )
    );
}

fn print_binding(binding: &OrchestrationBinding) {
    print!(
        "{}",
        runinator_platform::formatting::table(
            &[
                "id",
                "status",
                "pipeline",
                "correlation",
                "generation",
                "revision",
                "digest",
                "epoch",
                "phase",
                "attempt",
                "version",
            ],
            &[vec![
                binding.id.to_string(),
                binding.status.as_str().to_string(),
                binding.pipeline_id.to_string(),
                format!("{}/{}", binding.scope, binding.correlation_key),
                binding.generation.to_string(),
                binding.pipeline_revision.to_string(),
                binding.pipeline_digest.clone(),
                binding.current_epoch.to_string(),
                binding.current_phase.clone().unwrap_or_else(|| "-".into()),
                binding.current_attempt.to_string(),
                binding.version.to_string(),
            ]],
        )
    );
}

fn print_timeline(events: &[OrchestrationEventReduction]) {
    let rows = events
        .iter()
        .map(|event| {
            vec![
                event.sequence.to_string(),
                event.winner.clone().unwrap_or_else(|| "-".into()),
                event.suppressed_intents.join(","),
                event.disposition.clone(),
                event.binding_version.to_string(),
                output::time(Some(event.created_at)),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(
            &[
                "SEQ",
                "WINNER",
                "SUPPRESSED",
                "DISPOSITION",
                "VERSION",
                "CREATED"
            ],
            &rows,
        )
    );
}

fn print_serializable(value: &impl serde::Serialize, json_output: bool) -> Result<()> {
    print_value(&serde_json::to_value(value)?.into(), json_output)
}

fn print_value(value: &Value, json_output: bool) -> Result<()> {
    if json_output {
        return output::json(value);
    }
    print!("{}", runinator_platform::formatting::value_table(value)?);
    Ok(())
}
