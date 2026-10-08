use super::*;

use runinator_models::pipelines::{Pipeline, PipelineRun};

use runinator_ctl_core::cli::{
    CliTimelineFormat, PipelineCommands, PipelineOwnerCommands, PipelineTriggerCommands,
};

/// how often a followed pipeline run is re-read.
const FOLLOW_INTERVAL: Duration = Duration::from_secs(2);
const WATCH_INTERVAL_MINIMUM: u64 = 1;

pub(super) async fn pipelines(
    client: &Client,
    command: &PipelineCommands,
    json_output: bool,
) -> Result<()> {
    match command {
        PipelineCommands::List => {
            let pipelines = client.fetch_pipelines().await?;
            if json_output {
                return output::json(&pipelines);
            }
            print_pipelines(&pipelines);
            Ok(())
        }
        PipelineCommands::Show { pipeline } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            if json_output {
                return output::json(&pipeline);
            }
            print_pipeline(&pipeline);
            Ok(())
        }
        PipelineCommands::Owner { command } => {
            let (reference, org) = match command {
                PipelineOwnerCommands::Show { pipeline } => (pipeline, None),
                PipelineOwnerCommands::Set { pipeline, org } => (pipeline, Some(*org)),
            };
            let pipeline = resolve_pipeline(client, reference).await?;
            let id = pipeline_id(&pipeline)?;
            let value = match org {
                None => client.fetch_resource_owner("pipeline", id).await?,
                Some(org) => {
                    client
                        .transfer_resource_owner(
                            "pipeline",
                            id,
                            if org.is_some() {
                                "organization"
                            } else {
                                "platform"
                            },
                            org,
                        )
                        .await?
                }
            };
            print_value(&value, json_output)
        }
        PipelineCommands::Triggers { command } => {
            let value = match command {
                PipelineTriggerCommands::List { pipeline } => {
                    let pipeline = resolve_pipeline(client, pipeline).await?;
                    client
                        .fetch_pipeline_triggers(pipeline_id(&pipeline)?)
                        .await?
                }
                PipelineTriggerCommands::Apply { pipeline, file } => {
                    let pipeline = resolve_pipeline(client, pipeline).await?;
                    let trigger = params::load_json_file(file)?;
                    let trigger_id = trigger
                        .get("id")
                        .and_then(Value::as_str)
                        .map(Uuid::parse_str)
                        .transpose()?;
                    client
                        .apply_pipeline_trigger(pipeline_id(&pipeline)?, trigger_id, &trigger)
                        .await?
                }
                PipelineTriggerCommands::Delete { id } => {
                    client.delete_pipeline_trigger(*id).await?
                }
            };
            print_value(&value, json_output)
        }
        PipelineCommands::Run {
            pipeline,
            params,
            json_file,
            revision,
            from,
            follow,
        } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let pipeline_id = pipeline_id(&pipeline)?;
            let parameters = params::load_object(json_file.as_deref(), params)?;
            let run = client
                .create_pipeline_run_with_context(
                    pipeline_id,
                    parameters,
                    *revision,
                    from.as_deref(),
                )
                .await?;
            let run = match follow {
                true => follow_run(client, run.id).await?,
                false => run,
            };
            if json_output {
                return output::json(&run);
            }
            println!("pipeline run {} [{}]", run.id, run.status.as_str());
            Ok(())
        }
        PipelineCommands::Ingress {
            pipeline,
            correlation,
            source,
            event_type,
            event_id,
            params,
            json_file,
        } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let event_id = event_id
                .clone()
                .unwrap_or_else(|| Uuid::now_v7().to_string());
            let response = client
                .ingress_pipeline(
                    pipeline_id(&pipeline)?,
                    &PipelineIngressRequest {
                        source: source.clone(),
                        event_id: event_id.clone(),
                        event_type: event_type.clone(),
                        correlation_key: correlation.clone(),
                        payload: params::load_object(json_file.as_deref(), params)?,
                        provenance: json!({ "origin": "runinatorctl" }),
                    },
                )
                .await?;
            if json_output {
                return output::json(&response);
            }
            println!(
                "ingress {} for {} [{}]{}",
                response.disposition,
                pipeline.name,
                event_id,
                response
                    .orchestration_binding_id
                    .as_deref()
                    .map(|id| format!(" mission {id}"))
                    .unwrap_or_default(),
            );
            Ok(())
        }
        PipelineCommands::IngressStatus { scope, correlation } => {
            let value = client.fetch_ingress_admission(scope, correlation).await?;
            print_value(&value, json_output)
        }
        PipelineCommands::IngressTimeline { scope, correlation } => {
            let value = client.fetch_ingress_timeline(scope, correlation).await?;
            print_value(&value, json_output)
        }
        PipelineCommands::Revisions { pipeline, limit } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let revisions = client
                .fetch_pipeline_revisions(pipeline_id(&pipeline)?, Some(*limit))
                .await?;
            if json_output {
                return output::json(&revisions);
            }
            let rows = revisions
                .iter()
                .map(|revision| {
                    vec![
                        revision.revision.to_string(),
                        revision.digest.clone(),
                        revision.source.to_string(),
                        revision.name.clone(),
                        output::time(revision.created_at),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &["REV", "DIGEST", "SOURCE", "NAME", "CREATED"],
                    &rows
                )
            );
            Ok(())
        }
        PipelineCommands::Revision { pipeline, revision } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let found = client
                .fetch_pipeline_revision(pipeline_id(&pipeline)?, *revision)
                .await?;
            if json_output {
                return output::json(&found);
            }
            print!("{}", runinator_platform::formatting::value_table(&found)?);
            Ok(())
        }
        PipelineCommands::Runs {
            pipeline,
            status,
            open,
        } => {
            let pipeline_id = match pipeline {
                Some(pipeline) => Some(pipeline_id(&resolve_pipeline(client, pipeline).await?)?),
                None => None,
            };
            let mut runs = client.fetch_pipeline_runs(pipeline_id).await?;
            if let Some(status) = status {
                let status = parse_workflow_status(status)?;
                runs.retain(|run| run.status == status);
            }
            if *open {
                runs.retain(|run| !run.status.is_terminal());
            }
            runs.sort_by_key(|run| std::cmp::Reverse(run.created_at));
            if json_output {
                return output::json(&runs);
            }
            print_runs(&runs);
            Ok(())
        }
        PipelineCommands::RunShow { run_id } => {
            let detail = client.fetch_pipeline_run(*run_id).await?;
            if json_output {
                return output::json(&detail);
            }
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &["id", "pipeline", "status", "created", "message"],
                    &[vec![
                        detail.run.id.to_string(),
                        detail.run.pipeline_id.to_string(),
                        detail.run.status.as_str().to_string(),
                        output::time(Some(detail.run.created_at)),
                        detail.run.message.clone().unwrap_or_else(|| "-".into()),
                    ]],
                )
            );
            let rows = detail
                .members
                .iter()
                .map(|member| {
                    vec![
                        member.id.to_string(),
                        member.workflow_id.to_string(),
                        member.status.as_str().to_string(),
                        output::time(Some(member.created_at)),
                    ]
                })
                .collect::<Vec<_>>();
            print!(
                "{}",
                runinator_platform::formatting::table(
                    &["MEMBER RUN", "WORKFLOW", "STATUS", "CREATED"],
                    &rows
                )
            );
            Ok(())
        }
        PipelineCommands::RunTimeline { run_id, format } => {
            print_pipeline_timeline(client, *run_id, *format, json_output).await?;
            Ok(())
        }
        PipelineCommands::RunWatch {
            run_id,
            interval_seconds,
            format,
        } => {
            let machine_output = json_output || matches!(format, CliTimelineFormat::Json);
            let mut display = output::LiveDisplay::new(machine_output);
            loop {
                display.begin_frame();
                let run = print_pipeline_timeline(client, *run_id, *format, json_output).await?;
                display.flush()?;
                if run.status.is_terminal() {
                    break;
                }
                time::sleep(Duration::from_secs(
                    (*interval_seconds).max(WATCH_INTERVAL_MINIMUM),
                ))
                .await;
            }
            Ok(())
        }
        PipelineCommands::Cancel { run_id } => {
            let response = client.cancel_pipeline_run(*run_id).await?;
            if json_output {
                return output::json(&response);
            }
            println!("{}", response.message);
            Ok(())
        }
        PipelineCommands::DeleteRun { run_id } => {
            let response = client.delete_pipeline_run(*run_id).await?;
            if json_output {
                return output::json(&response);
            }
            println!("{}", response.message);
            Ok(())
        }
        PipelineCommands::Pause { run_id } => {
            let response = client.pause_pipeline_run(*run_id).await?;
            if json_output {
                return output::json(&response);
            }
            println!("{}", response.message);
            Ok(())
        }
        PipelineCommands::Resume { run_id } => {
            let response = client.resume_pipeline_run(*run_id).await?;
            if json_output {
                return output::json(&response);
            }
            println!("{}", response.message);
            Ok(())
        }
        PipelineCommands::Resolve {
            run_id,
            decision,
            by,
            message,
        } => {
            let run = client
                .resolve_pipeline_run(
                    *run_id,
                    decision.as_str(),
                    by.as_deref(),
                    message.as_deref(),
                )
                .await?;
            if json_output {
                return output::json(&run);
            }
            println!(
                "resolved pipeline run {} as {} [{}]",
                run.id,
                decision.as_str(),
                run.status.as_str()
            );
            Ok(())
        }
        PipelineCommands::Retry {
            run_id,
            member,
            params,
            json_file,
        } => {
            let parameters = params::load_object(json_file.as_deref(), params)?;
            let attempt = client
                .retry_pipeline_member(*run_id, member, parameters)
                .await?;
            if json_output {
                return output::json(&attempt);
            }
            println!(
                "retried {} as attempt {} [{}]",
                attempt.member_key,
                attempt.attempt,
                attempt.status.as_str()
            );
            Ok(())
        }
        PipelineCommands::Delete { pipeline } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let pipeline_id = pipeline_id(&pipeline)?;
            client.delete_pipeline(pipeline_id).await?;
            if json_output {
                return output::json(&json!({ "deleted": pipeline_id }));
            }
            println!("deleted pipeline {}", pipeline.name);
            Ok(())
        }
        PipelineCommands::Enable { pipeline } | PipelineCommands::Disable { pipeline } => {
            let pipeline = resolve_pipeline(client, pipeline).await?;
            let enabled = matches!(command, PipelineCommands::Enable { .. });
            let saved = client
                .set_pipeline_enabled(pipeline_id(&pipeline)?, enabled)
                .await?;
            if json_output {
                return output::json(&saved);
            }
            println!(
                "pipeline {} {}",
                saved.name,
                if saved.enabled { "enabled" } else { "disabled" }
            );
            Ok(())
        }
    }
}

async fn print_pipeline_timeline(
    client: &Client,
    run_id: Uuid,
    format: CliTimelineFormat,
    json_output: bool,
) -> Result<PipelineRun> {
    let detail = client.fetch_pipeline_run(run_id).await?;
    if json_output || matches!(format, CliTimelineFormat::Json) {
        output::json(&detail)?;
    } else {
        match format {
            CliTimelineFormat::Table => print!("{}", timeline::pipeline_table(&detail)),
            CliTimelineFormat::Graph => print!("{}", timeline::pipeline_graph(&detail)),
            CliTimelineFormat::Json => unreachable!("json handled above"),
        }
    }
    Ok(detail.run)
}

/// Resolve a pipeline by UUID or its canonical `namespace.key` path. Display-name and bare-key
/// aliases are intentionally not accepted: names are presentation, not pipeline identity.
pub(super) async fn resolve_pipeline(client: &Client, reference: &str) -> Result<Pipeline> {
    if let Ok(id) = reference.parse::<Uuid>() {
        return Ok(client.fetch_pipeline(id).await?);
    }
    client
        .fetch_pipelines()
        .await?
        .into_iter()
        .find(|pipeline| {
            pipeline.namespace.is_some()
                && pipeline.key.is_some()
                && pipeline.artifact_path().qualified() == reference
        })
        .ok_or_else(|| err(format!("pipeline '{reference}' not found")))
}

pub(super) fn pipeline_id(pipeline: &Pipeline) -> Result<Uuid> {
    pipeline
        .id
        .ok_or_else(|| err("pipeline has no persisted id"))
}

/// re-read the run until it settles.
async fn follow_run(client: &Client, run_id: Uuid) -> Result<PipelineRun> {
    loop {
        let detail = client.fetch_pipeline_run(run_id).await?;
        if detail.run.status.is_terminal() {
            return Ok(detail.run);
        }
        time::sleep(FOLLOW_INTERVAL).await;
    }
}

fn print_pipelines(pipelines: &[Pipeline]) {
    let rows = pipelines
        .iter()
        .map(|pipeline| {
            vec![
                pipeline
                    .id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "-".into()),
                pipeline.artifact_path().qualified(),
                pipeline.name.clone(),
                pipeline.enabled.to_string(),
                pipeline.graph.members.len().to_string(),
                pipeline.description.clone().unwrap_or_default(),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(
            &["ID", "PATH", "NAME", "ENABLED", "MEMBERS", "DESCRIPTION"],
            &rows
        )
    );
}

fn print_pipeline(pipeline: &Pipeline) {
    print!(
        "{}",
        runinator_platform::formatting::table(
            &["id", "path", "name", "enabled", "description"],
            &[vec![
                pipeline
                    .id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "unsaved".into()),
                pipeline.artifact_path().qualified(),
                pipeline.name.clone(),
                pipeline.enabled.to_string(),
                pipeline.description.clone().unwrap_or_else(|| "-".into()),
            ]],
        )
    );
    let rows = pipeline
        .graph
        .members
        .iter()
        .map(|member| {
            vec![
                member.key.clone(),
                member.workflow_id.to_string(),
                member.failure_mode.as_str().to_string(),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(&["MEMBER", "WORKFLOW", "ON FAILURE"], &rows)
    );
}

fn print_runs(runs: &[PipelineRun]) {
    let rows = runs
        .iter()
        .map(|run| {
            vec![
                run.id.to_string(),
                run.pipeline_id.to_string(),
                run.status.as_str().to_string(),
                output::time(Some(run.created_at)),
                run.message.clone().unwrap_or_default(),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(
            &["ID", "PIPELINE", "STATUS", "CREATED", "MESSAGE"],
            &rows
        )
    );
}

fn print_value(value: &Value, json_output: bool) -> Result<()> {
    if json_output {
        return output::json(value);
    }
    print!("{}", runinator_platform::formatting::value_table(value)?);
    Ok(())
}
