use crate::{
    KubernetesExecutorConfig,
    errors::{API, TRANSFER},
    resources, session,
};
use futures::{AsyncBufReadExt, AsyncReadExt, StreamExt};
use k8s_openapi::api::{batch::v1::Job, core::v1::Pod, networking::v1::NetworkPolicy};
use kube::{
    Api, Client,
    api::{LogParams, PostParams},
};
use runinator_package_runtime::{
    ContainerPaths, InvocationOutcome, InvocationRequest, PreparationPlan, RunnerInvocation,
    runner_transfer,
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::{ContainerSpec, LineSink};
use std::{
    fs,
    io::{Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

/// stages and collects one already-owned Job while the caller retains its lease and cleanup guard.
pub(crate) struct InvocationSession<'a> {
    pub config: &'a KubernetesExecutorConfig,
    pub request: &'a InvocationRequest,
    pub client: Client,
    pub created: Job,
    pub plan: PreparationPlan,
    pub logs: Option<Arc<dyn LineSink>>,
    pub token: CancellationToken,
    pub started: Instant,
    pub deadline: Instant,
}

impl InvocationSession<'_> {
    pub async fn run(self) -> Result<InvocationOutcome, SendableError> {
        let Self {
            config,
            request,
            client,
            created,
            plan,
            logs,
            token,
            started,
            deadline,
        } = self;

        let pods: Api<Pod> = Api::namespaced(client.clone(), &config.namespace);
        let policies: Api<NetworkPolicy> = Api::namespaced(client.clone(), &config.namespace);
        let name = created
            .metadata
            .name
            .as_deref()
            .ok_or_else(|| API.error("invocation Job has no name"))?;
        let max_output = request.max_output_bytes()?;
        let policy = resources::network_policy(config, &created, request.limits.network)?;
        match session::wait(
            policies.create(&PostParams::default(), &policy),
            deadline,
            &token,
        )
        .await?
        {
            Ok(actual) => crate::job_validation::network_policy(&policy, &actual)?,
            Err(kube::Error::Api(error)) if error.code == 409 => {
                let existing = session::bounded(policies.get(name), deadline, &token).await?;
                crate::job_validation::network_policy(&policy, &existing)?;
            }
            Err(error) => return Err(API.error(error)),
        }
        let pod = session::wait_pod(&pods, &created, deadline, &token).await?;
        let pod = pod
            .metadata
            .name
            .ok_or_else(|| API.error("invocation pod has no name"))?;
        let paths = Arc::new(ContainerPaths::new(request, logs)?);
        let exec = crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token);
        let scratch = tempfile::tempdir()?;
        let already_started = remote_exists(&exec, "/runinator/start", scratch.path()).await?;
        if !already_started {
            exec.run(
                &runner_command("probe-pids", &config.pid_cap.to_string()),
                None,
                &scratch.path().join("pid-probe"),
                65536,
            )
            .await?;
            if !request.limits.network {
                crate::readiness::ensure_network_denied(
                    client.clone(),
                    config,
                    &pods,
                    &pod,
                    &scratch.path().join("network-probe"),
                    deadline,
                    &token,
                )
                .await?;
            }
            for (host, target) in paths.mounts() {
                stage_directory(&exec, host, target, scratch.path()).await?;
            }
            let mapped = paths.request(request)?;
            let runtime = scratch.path().join("runtime");
            fs::create_dir(&runtime)?;
            runinator_package_runtime::stage_invocation_payload(&runtime, &mapped)?;
            let mut environment = plan.environment.clone();
            environment.extend(paths.apply(ContainerSpec::new("", "")).env);
            environment.extend(std::collections::BTreeMap::from([
                ("RUNINATOR_HANDLER".into(), request.handler.clone()),
                ("RUNINATOR_INPUT".into(), "/runinator/input.json".into()),
                ("RUNINATOR_CONTEXT".into(), "/runinator/context.json".into()),
                ("RUNINATOR_OUTPUT".into(), "/runinator/output.json".into()),
            ]));
            if let Some(settings) = request.context.get("foreign_code") {
                let settings: runinator_package_runtime::ForeignInvocation =
                    settings.decode().map_err(|error| TRANSFER.error(error))?;
                environment.extend(settings.environment);
            }
            let mut mapped = mapped;
            mapped.package_path = "/package".into();
            let runner = RunnerInvocation {
                protocol: 1,
                command: plan.command,
                environment,
                request: mapped,
                timeout_millis: deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .try_into()
                    .unwrap_or(u64::MAX),
            };
            fs::write(runtime.join("runner.json"), serde_json::to_vec(&runner)?)?;
            stage_directory(&exec, &runtime, "/runinator", scratch.path()).await?;
            if let Some(controls) = controls_path(request) {
                // staging can copy controls already queued during preparation; stream them once.
                write_bytes(
                    &exec,
                    &paths.to_container(&controls.to_string_lossy()),
                    b"",
                    scratch.path(),
                    false,
                )
                .await?;
            }
            write_bytes(&exec, "/runinator/start", b"", scratch.path(), false).await?;
        }
        let source = session::bounded(
            pods.log_stream(
                &pod,
                &LogParams {
                    container: Some("payload".into()),
                    follow: true,
                    ..Default::default()
                },
            ),
            deadline,
            &token,
        )
        .await?;
        let budget = 8 * 1024 * 1024;
        let mut lines = source.take((budget + 1) as u64).lines();
        let mut log_open = true;
        let mut collector = crate::execution_logs::ExecutionLogs {
            pods: pods.clone(),
            pod: pod.clone(),
            paths: paths.clone(),
            deadline,
            token: token.clone(),
            bytes: 0,
            budget,
            completed: false,
        };
        let mut result_status = None;
        let mut controls_offset = 0u64;
        let mut poll = tokio::time::interval(Duration::from_millis(200));
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let output = scratch.path().join("response");
        loop {
            session::check(deadline, &token)?;
            tokio::select! {
                biased;
                _ = token.cancelled() => { session::check(deadline, &token)?; }
                _ = tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)) => { session::check(deadline, &token)?; }
                _ = poll.tick() => {
                    sync_controls(&exec,request,&paths,scratch.path(),&mut controls_offset).await?;
                    if result_status.is_none() && remote_exists(&exec,"/runinator/result.json",scratch.path()).await? {
                        exec.run(&runner_command("read","/runinator/result.json"), None, &output, 64*1024).await?;
                        let result: serde_json::Value = serde_json::from_slice(&fs::read(&output)?).map_err(|error| TRANSFER.error(error))?;
                        if result["protocol"] != 1 { return Err(TRANSFER.error("unsupported runner result protocol")); }
                        result_status = Some(result["success"].as_bool().ok_or_else(|| TRANSFER.error("runner result has no boolean status"))?);
                    }
                }
                line = lines.next(), if log_open => {
                    match line {
                        Some(line) => collector.line(&line.map_err(|error| TRANSFER.error(error))?).await?,
                        None => log_open = false,
                    }
                }

            }
            if collector.completed && result_status.is_some() {
                break;
            }
            if !log_open && !collector.completed {
                return Err(TRANSFER.error("runner logs ended before invocation completion"));
            }
        }
        for (host, target) in paths.mounts() {
            if target == "/workspace" {
                let archive = scratch.path().join("workspace.oci");
                crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token)
                    .run(
                        &runner_command("collect", target),
                        None,
                        &archive,
                        transfer_budget(),
                    )
                    .await?;
                let host = host.clone();
                tokio::task::spawn_blocking(move || {
                    runner_transfer::import_directory(
                        fs::File::open(archive)?,
                        &host,
                        Default::default(),
                    )
                })
                .await
                .map_err(|error| TRANSFER.error(error))??;
            }
        }
        if result_status == Some(false) {
            let error = scratch.path().join("error");
            exec.run(
                &runner_command("read", "/runinator/error.json"),
                None,
                &error,
                64 * 1024,
            )
            .await?;
            return Err(read_error(&error)?);
        }
        crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token)
            .run(
                &runner_command("read", "/runinator/output.json"),
                None,
                &output,
                64 * 1024 * 1024,
            )
            .await?;

        let value = paths.output(runinator_package_runtime::read_output_value(
            &output, max_output,
        )?)?;
        write_bytes(&exec, "/runinator/finish", b"", scratch.path(), false).await?;
        Ok(InvocationOutcome {
            output: value,
            stdout: String::new(),
            stderr: String::new(),
            truncated: false,
            duration: started.elapsed(),
        })
    }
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
    let Some(controls) = controls_path(request) else {
        return Ok(());
    };
    let bytes = read_controls(&controls, *offset)?;
    if bytes.is_empty() {
        return Ok(());
    }
    write_bytes(
        exec,
        &paths.to_container(&controls.to_string_lossy()),
        &bytes,
        scratch,
        true,
    )
    .await?;
    *offset += bytes.len() as u64;
    Ok(())
}

fn controls_path(request: &InvocationRequest) -> Option<PathBuf> {
    request
        .context
        .get("request")?
        .get("events_jsonl_path")?
        .as_str()
        .filter(|path| !path.is_empty())
        .map(|path| Path::new(path).with_file_name("package-controls.jsonl"))
}

fn read_controls(path: &Path, offset: u64) -> Result<Vec<u8>, SendableError> {
    use std::io::Read;
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(TRANSFER.error(error)),
    };
    let size = file.metadata()?.len();
    let length = size
        .checked_sub(offset)
        .ok_or_else(|| TRANSFER.error("terminal control stream was truncated"))?
        .min(1024 * 1024);
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != length {
        return Err(TRANSFER.error("terminal control stream changed during transfer"));
    }
    Ok(bytes)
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

#[cfg(test)]
#[path = "invocation_session_tests.rs"]
mod tests;
