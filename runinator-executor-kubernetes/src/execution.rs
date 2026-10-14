use crate::{
    KubernetesExecutorConfig,
    errors::{API, TRANSFER},
    job_guard::JobGuard,
    preparation, resources, session,
};
use futures::{AsyncBufReadExt, AsyncReadExt, StreamExt};
use k8s_openapi::api::{batch::v1::Job, core::v1::Pod, networking::v1::NetworkPolicy};
use kube::{
    Api, Client,
    api::{LogParams, PostParams},
};
use runinator_package_runtime::{
    ContainerPaths, InvocationOutcome, InvocationRequest, RunnerInvocation, runner_transfer,
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::{ContainerSpec, LineSink, Stream};
use std::{
    fs,
    io::{Seek, SeekFrom},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

pub async fn invoke(
    config: &KubernetesExecutorConfig,
    request: &InvocationRequest,
    logs: Option<Arc<dyn LineSink>>,
    token: CancellationToken,
) -> Result<InvocationOutcome, SendableError> {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(request.effective_timeout_secs());
    let client = Client::try_default()
        .await
        .map_err(|error| API.error(error))?;
    let (_prepared, image, plan) = preparation::prepare(
        client.clone(),
        config,
        request,
        logs.clone(),
        deadline,
        token.clone(),
    )
    .await?;
    session::check(deadline, &token)?;
    let jobs: Api<Job> = Api::namespaced(client.clone(), &config.namespace);
    let pods: Api<Pod> = Api::namespaced(client.clone(), &config.namespace);
    let policies: Api<NetworkPolicy> = Api::namespaced(client.clone(), &config.namespace);
    let name = invocation_name(request);
    // An unknown create outcome is recovered by name; a second Job is never launched for it.
    let job = resources::invocation_job(
        config,
        request,
        &image,
        &name,
        deadline
            .saturating_duration_since(Instant::now())
            .as_secs()
            .max(1),
    )?;
    let created = match jobs.create(&PostParams::default(), &job).await {
        Ok(job) => job,
        Err(kube::Error::Api(error)) if error.code == 409 => {
            let existing = jobs.get(&name).await.map_err(|error| API.error(error))?;
            verify_job(&job, &existing)?;
            existing
        }
        Err(error) => match jobs.get_opt(&name).await {
            Ok(Some(existing)) => {
                verify_job(&job, &existing)?;
                existing
            }
            _ => return Err(API.error(error)),
        },
    };
    let mut guard = JobGuard {
        api: jobs,
        uid: created.metadata.uid.clone(),
        name: Some(name.clone()),
    };
    let result = async {
        let policy = resources::network_policy(config, &created, request.limits.network)?;
        match policies.create(&PostParams::default(), &policy).await {
            Ok(_) => {}, Err(kube::Error::Api(error)) if error.code == 409 => {}, Err(error) => return Err(API.error(error)),
        }
        let pod = session::wait_pod(&pods, &name, deadline, &token).await?;
        let pod = pod.metadata.name.ok_or_else(|| API.error("invocation pod has no name"))?;
        let paths = Arc::new(ContainerPaths::new(request, logs)?);
        let exec = crate::exec_session::ExecSession::new(&pods,&pod,deadline,&token);
        let scratch = tempfile::tempdir()?;
        let already_started = remote_exists(&exec, "/runinator/start", scratch.path()).await?;
        if !already_started {
            if !request.limits.network {
                crate::readiness::ensure_network_denied(client.clone(),config,&pods,&pod,&scratch.path().join("network-probe"),deadline,&token).await?;
            }
        for (host, target) in paths.mounts() {
            stage_directory(&exec, host, target, scratch.path()).await?;
        }
        let mapped = paths.request(request)?;
        let runtime = scratch.path().join("runtime"); fs::create_dir(&runtime)?;
        runinator_package_runtime::stage_invocation_payload(&runtime, &mapped)?;
        let mut environment = plan.environment.clone();
        environment.extend(paths.apply(ContainerSpec::new("", "")).env);
        environment.extend(std::collections::BTreeMap::from([
            ("RUNINATOR_HANDLER".into(),request.handler.clone()),
            ("RUNINATOR_INPUT".into(),"/runinator/input.json".into()),
            ("RUNINATOR_CONTEXT".into(),"/runinator/context.json".into()),
            ("RUNINATOR_OUTPUT".into(),"/runinator/output.json".into()),
        ]));
        if let Some(settings) = request.context.get("foreign_code") {
            let settings: runinator_package_runtime::ForeignInvocation = settings.decode().map_err(|error| TRANSFER.error(error))?;
            environment.extend(settings.environment);
        }
        let mut mapped = mapped; mapped.package_path = "/package".into();
        let runner = RunnerInvocation {protocol:1, command:plan.command, environment, request:mapped,
            timeout_millis:deadline.saturating_duration_since(Instant::now()).as_millis().try_into().unwrap_or(u64::MAX)};
        fs::write(runtime.join("runner.json"),serde_json::to_vec(&runner)?)?;
        stage_directory(&exec, &runtime, "/runinator", scratch.path()).await?;
        write_bytes(&exec, "/runinator/start", b"", scratch.path(), false).await?;
        }
        let source = pods.log_stream(&pod, &LogParams {container:Some("payload".into()), follow:true, ..Default::default()})
            .await.map_err(|error| API.error(error))?;
        let budget = 8 * 1024 * 1024;
        let mut lines = source.take((budget + 1) as u64).lines();
        let mut log_open = true;
        let mut collector = crate::execution_logs::ExecutionLogs {pods:pods.clone(),pod:pod.clone(),paths:paths.clone(),deadline,token:token.clone(),bytes:0,budget,completed:false};
        let mut result_status = None;
        let mut controls_offset = 0u64;
        let output = scratch.path().join("response");
        loop {
            session::check(deadline, &token)?;
            tokio::select! {
                line = lines.next(), if log_open => {
                    match line {
                        Some(line) => collector.line(&line.map_err(|error| TRANSFER.error(error))?).await?,
                        None => log_open = false,
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(200)) => {
                    sync_controls(&exec,request,&paths,scratch.path(),&mut controls_offset).await?;
                    let command = runner_command("read","/runinator/result.json");
                    if remote_exists(&exec,"/runinator/result.json",scratch.path()).await? {
                        crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token).run(&command, None, &output, 64*1024).await?;
                        let result: serde_json::Value = serde_json::from_slice(&fs::read(&output)?).map_err(|error| TRANSFER.error(error))?;
                        if result["protocol"] != 1 { return Err(TRANSFER.error("unsupported runner result protocol")); }
                        result_status = Some(result["success"] == true);
                    }
                }
            }
            if collector.completed && result_status.is_some() { break; }
            if !log_open && !collector.completed {return Err(TRANSFER.error("runner logs ended before invocation completion"));}
        }
        for (host,target) in paths.mounts() {
            if target == "/workspace" {
                let archive = scratch.path().join("workspace.oci");
                crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token).run(&runner_command("collect",target), None, &archive, transfer_budget()).await?;
                let host = host.clone();
                tokio::task::spawn_blocking(move || runner_transfer::import_directory(fs::File::open(archive)?,&host,Default::default()))
                    .await.map_err(|error| TRANSFER.error(error))??;
            }
        }
        if result_status == Some(false) {
            let error = scratch.path().join("error");
            exec.run(&runner_command("read","/runinator/error.json"),None,&error,64*1024).await?;
            return Err(read_error(&error)?);
        }
        crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token).run(&runner_command("read","/runinator/output.json"), None, &output, 64*1024*1024).await?;
        let max_output = request.context.get("foreign_code").and_then(|settings| settings.get("max_output_bytes")).and_then(|value| value.as_i64()).unwrap_or(1024*1024) as usize;
        let value = paths.output(runinator_package_runtime::read_output_value(&output,max_output)?)?;
        write_bytes(&exec,"/runinator/finish",b"",scratch.path(),false).await?;
        Ok(InvocationOutcome {output:value,stdout:String::new(),stderr:String::new(),truncated:false,duration:started.elapsed()})
    }.await;
    guard.cleanup().await;
    result
}

fn invocation_name(request: &InvocationRequest) -> String {
    let context = &request.context;
    let identity = context
        .get("effect_id")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let attempt = context
        .get("attempt")
        .and_then(|value| value.as_i64())
        .unwrap_or(0);
    format!(
        "runinator-invoke-{}",
        &runinator_hash::sha256_hex(format!("{identity}:{attempt}").as_bytes())[..40]
    )
}
fn runner_command(operation: &str, path: &str) -> Vec<String> {
    vec![
        "/usr/local/bin/runinator-package-runner".into(),
        operation.into(),
        path.into(),
    ]
}
fn transfer_budget() -> u64 {
    256 * 1024 * 1024 * 1024
}

async fn stage_directory(
    exec: &crate::exec_session::ExecSession<'_>,
    root: &Path,
    target: &str,
    scratch: &Path,
) -> Result<(), SendableError> {
    let archive = scratch.join("upload.oci");
    let source = root.to_owned();
    let output = archive.clone();
    tokio::task::spawn_blocking(move || {
        runner_transfer::export_directory(&source, fs::File::create(output)?, Default::default())
    })
    .await
    .map_err(|error| TRANSFER.error(error))??;
    exec.run(
        &runner_command("stage", target),
        Some(fs::File::open(archive)?),
        &scratch.join("stage-response"),
        64 * 1024,
    )
    .await
}
async fn write_bytes(
    exec: &crate::exec_session::ExecSession<'_>,
    path: &str,
    bytes: &[u8],
    scratch: &Path,
    append: bool,
) -> Result<(), SendableError> {
    let input = scratch.join("control");
    fs::write(&input, bytes)?;
    exec.run(
        &runner_command(if append { "append" } else { "write" }, path),
        Some(fs::File::open(input)?),
        &scratch.join("write-response"),
        64 * 1024,
    )
    .await
}
async fn sync_controls(
    exec: &crate::exec_session::ExecSession<'_>,
    request: &InvocationRequest,
    paths: &ContainerPaths,
    scratch: &Path,
    offset: &mut u64,
) -> Result<(), SendableError> {
    let Some(path) = request
        .context
        .get("request")
        .and_then(|request| request.get("events_jsonl_path"))
        .and_then(|value| value.as_str())
        .filter(|path| !path.is_empty())
    else {
        return Ok(());
    };
    let controls = Path::new(path).with_file_name("package-controls.jsonl");
    if let Ok(mut file) = fs::File::open(&controls) {
        let size = file.metadata()?.len();
        if size > *offset {
            use std::io::Read;
            file.seek(SeekFrom::Start(*offset))?;
            let mut bytes = Vec::new();
            file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > 1024 * 1024 {
                return Err(TRANSFER.error("terminal controls exceeded byte budget"));
            }
            write_bytes(
                exec,
                &paths.to_container(&controls.to_string_lossy()),
                &bytes,
                scratch,
                true,
            )
            .await?;
            *offset = size;
        }
    }
    Ok(())
}
pub(crate) fn decode_log(line: &str) -> Result<(Stream, String), SendableError> {
    if let Ok(frame) = serde_json::from_str::<serde_json::Value>(line)
        && frame.get("runner_protocol").is_some()
    {
        if frame["runner_protocol"] != 1 {
            return Err(TRANSFER.error("unsupported runner log protocol"));
        }
        let stream = match frame["stream"].as_str() {
            Some("stdout") => Stream::Stdout,
            Some("stderr") => Stream::Stderr,
            _ => return Err(TRANSFER.error("invalid runner log stream")),
        };
        return Ok((
            stream,
            frame["line"]
                .as_str()
                .ok_or_else(|| TRANSFER.error("runner log has no line"))?
                .into(),
        ));
    }
    Ok((Stream::Stdout, line.into()))
}
fn read_error(path: &Path) -> Result<SendableError, SendableError> {
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(path)?).map_err(|error| TRANSFER.error(error))?;
    let field = |name| {
        value[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| TRANSFER.error("incomplete runner error"))
    };
    let error = runinator_platform::errors::RuntimeError::from_report(
        field("code")?,
        field("key")?,
        field("message")?,
    )
    .map_err(|error| TRANSFER.error(error))?;
    Ok(Box::new(error))
}

async fn remote_exists(
    exec: &crate::exec_session::ExecSession<'_>,
    path: &str,
    scratch: &Path,
) -> Result<bool, SendableError> {
    let output = scratch.join("exists");
    exec.run(&runner_command("exists", path), None, &output, 64)
        .await?;
    serde_json::from_slice(&fs::read(output)?).map_err(|error| TRANSFER.error(error))
}

fn verify_job(expected: &Job, existing: &Job) -> Result<(), SendableError> {
    let expected_spec = expected
        .spec
        .as_ref()
        .ok_or_else(|| API.error("missing invocation Job spec"))?;
    let existing_spec = existing
        .spec
        .as_ref()
        .ok_or_else(|| API.error("existing Job has no spec"))?;
    let expected_pod = expected_spec
        .template
        .spec
        .as_ref()
        .ok_or_else(|| API.error("missing invocation pod spec"))?;
    let existing_pod = existing_spec
        .template
        .spec
        .as_ref()
        .ok_or_else(|| API.error("existing Job has no pod spec"))?;
    if existing
        .metadata
        .labels
        .as_ref()
        .and_then(|labels| labels.get("runinator.io/owned"))
        .map(String::as_str)
        != Some("true")
        || expected_pod
            .containers
            .first()
            .map(|container| (&container.image, &container.command))
            != existing_pod
                .containers
                .first()
                .map(|container| (&container.image, &container.command))
        || expected_pod.node_selector != existing_pod.node_selector
        || existing_spec.backoff_limit != Some(0)
    {
        return Err(API.error("existing invocation Job does not match this effect attempt"));
    }
    Ok(())
}
