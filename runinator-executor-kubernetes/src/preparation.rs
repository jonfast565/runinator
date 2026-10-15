use crate::{
    KubernetesExecutorConfig, errors::PREPARATION, job_guard::JobGuard, registry, resources,
    session,
};
use k8s_openapi::api::{batch::v1::Job, core::v1::Pod};
use kube::{Api, Client, api::PostParams};
use runinator_package_runtime::{
    HostProcessRequest, InvocationRequest, PreparationPlan, PreparedPackage,
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

pub async fn prepare(
    client: Client,
    config: &KubernetesExecutorConfig,
    request: &InvocationRequest,
    logs: Option<Arc<dyn LineSink>>,
    deadline: Instant,
    token: CancellationToken,
) -> Result<(PreparedPackage, String, PreparationPlan), SendableError> {
    let logs = runinator_package_runtime::preparation_log_sink(logs);
    let base = session::wait(
        registry::image_digest(config, &PreparationPlan::container_image(request)?),
        deadline,
        &token,
    )
    .await??;
    let runner = session::wait(
        registry::image_digest(config, &config.runner_image),
        deadline,
        &token,
    )
    .await??;
    let builder = session::wait(
        registry::image_digest(config, &config.builder_image),
        deadline,
        &token,
    )
    .await??;
    let identity = format!(
        "kubernetes-v1:{base}:{runner}:{builder}:{}",
        serde_json::to_string(&resources::node_selector(config))?
    );
    let client_for_build = client.clone();
    let mut config_for_build = config.clone();
    config_for_build.builder_image = builder;
    let request_for_build = request.clone();
    let handle = tokio::runtime::Handle::current();
    let prepared = tokio::task::spawn_blocking(move || {
        PreparedPackage::prepare_with(
            &request_for_build,
            &identity,
            deadline,
            &token,
            |environment| {
                fs::read_to_string(environment.join(".kubernetes-image"))
                    .ok()
                    .is_some_and(|image| {
                        handle
                            .block_on(session::wait(
                                registry::image_digest(&config_for_build, &image),
                                deadline,
                                &token,
                            ))
                            .and_then(|result| result)
                            .is_ok()
                    })
            },
            |environment| {
                let context = environment.join("context");
                fs::create_dir_all(context.join("adapter"))?;
                copy_source(&request_for_build.package_path, &context.join("package"))?;
                let plan = PreparationPlan::stage(
                    &request_for_build,
                    &context.join("adapter"),
                    "/environment/adapter",
                    "/environment",
                    true,
                )?;
                fs::write(
                    context.join("Dockerfile"),
                    dockerfile(
                        &base,
                        &runner,
                        &plan,
                        request_for_build.limits.network,
                        request_for_build.runtime.command.is_empty(),
                    ),
                )?;
                let key = environment
                    .file_name()
                    .and_then(|value| value.to_str())
                    .ok_or_else(|| PREPARATION.error("preparation cache identity is missing"))?;
                let image = handle.block_on(build_image(crate::image_build::ImageBuild {
                    client: client_for_build,
                    config: &config_for_build,
                    request: &request_for_build,
                    context: &context,
                    key,
                    logs,
                    deadline,
                    token: token.clone(),
                }))?;
                fs::write(environment.join(".kubernetes-image"), &image)?;
                fs::write(
                    environment.join(".kubernetes-plan"),
                    serde_json::to_vec(&plan)?,
                )?;
                Ok(())
            },
        )
    })
    .await
    .map_err(|error| PREPARATION.error(error))??;
    let image = fs::read_to_string(prepared.directory.join(".kubernetes-image"))?;
    let plan = serde_json::from_slice(&fs::read(prepared.directory.join(".kubernetes-plan"))?)
        .map_err(|error| PREPARATION.error(error))?;
    Ok((prepared, image, plan))
}

async fn build_image(build: crate::image_build::ImageBuild<'_>) -> Result<String, SendableError> {
    let lease = crate::executor_lease::ExecutorLease::acquire(
        Api::namespaced(build.client.clone(), &build.config.build_namespace),
        &format!("runinator-build-{}", &build.key[..40.min(build.key.len())]),
        build.deadline,
        &build.token,
    )
    .await?;
    let result = build_image_leased(build).await;
    lease.release().await;
    result
}
async fn build_image_leased(
    build: crate::image_build::ImageBuild<'_>,
) -> Result<String, SendableError> {
    let crate::image_build::ImageBuild {
        client,
        config,
        request,
        context,
        key,
        logs,
        deadline,
        token,
    } = build;
    let image = format!("{}:{key}", config.registry);
    if let Ok(digest) =
        session::wait(registry::image_digest(config, &image), deadline, &token).await?
    {
        return Ok(digest);
    }
    let jobs: Api<Job> = Api::namespaced(client.clone(), &config.build_namespace);
    let pods: Api<Pod> = Api::namespaced(client, &config.build_namespace);
    let name = format!("runinator-build-{}", uuid::Uuid::new_v4().simple());
    let job = resources::builder_job(
        config,
        request,
        &name,
        deadline.saturating_duration_since(Instant::now()).as_secs(),
    )?;
    let created =
        session::bounded(jobs.create(&PostParams::default(), &job), deadline, &token).await?;
    let mut guard = JobGuard {
        api: jobs,
        uid: created.metadata.uid.clone(),
        name: Some(name.clone()),
    };
    let result = async {
        crate::job_validation::job(&job, &created, request.effective_timeout_secs())?;
        let pod = session::wait_pod(&pods, &created, deadline, &token).await?;
        let pod_name = pod
            .metadata
            .name
            .ok_or_else(|| PREPARATION.error("builder pod has no name"))?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let forwards = async move {
            let mut connections = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    result = listener.accept(), if connections.len() < 32 => {
                        let (mut socket, _) = result?;
                        let pods = pods.clone();
                        let pod_name = pod_name.clone();
                        connections.spawn(async move {
                            let Ok(mut forward) = pods.portforward(&pod_name, &[1234]).await else { return; };
                            if let Some(mut stream) = forward.take_stream(1234) {
                                let _ = tokio::io::copy_bidirectional(&mut socket, &mut stream).await;
                            }
                        });
                    }
                    _ = connections.join_next(), if !connections.is_empty() => {}
                }
            }
            #[allow(unreachable_code)]
            Ok::<(), SendableError>(())
        };
        let metadata_directory = tempfile::tempdir()?;
        let metadata = metadata_directory.path().join("image.json");
        let mut environment =
            BTreeMap::from([("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into())]);
        if let Some(credentials) = &config.registry_credentials {
            environment.insert(
                "DOCKER_CONFIG".into(),
                credentials.to_string_lossy().into_owned(),
            );
        }
        let process = HostProcessRequest {
            inherit_environment: false,
            argv: vec![
                config.buildctl.to_string_lossy().into_owned(),
                "--addr".into(),
                format!("tcp://{address}"),
                "build".into(),
                "--frontend".into(),
                "dockerfile.v0".into(),
                "--local".into(),
                format!("context={}", context.display()),
                "--local".into(),
                format!("dockerfile={}", context.display()),
                "--output".into(),
                format!(
                    "type=image,name={image},push=true{}",
                    if config.registry_http {
                        ",registry.insecure=true"
                    } else {
                        ""
                    }
                ),
                "--metadata-file".into(),
                metadata.to_string_lossy().into_owned(),
                "--export-cache".into(),
                format!("type=registry,ref={image}-cache,mode=max"),
                "--import-cache".into(),
                format!("type=registry,ref={image}-cache"),
            ],
            environment,
            remove_environment: Vec::new(),
            working_directory: Some(context.into()),
            timeout: deadline.saturating_duration_since(Instant::now()),
            cancellation: token.clone(),
            logs,
        };
        let built = tokio::task::spawn_blocking(move || runinator_package_runtime::run_host_process(process));
        tokio::select! {
            result = built => result.map_err(|error| PREPARATION.error(error))??,
            result = forwards => {
                token.cancel();
                result?;
                return Err(PREPARATION.error("build control forwarding ended unexpectedly"));
            }
        };
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&metadata)?)
            .map_err(|error| PREPARATION.error(error))?;
        let digest = value["containerimage.digest"]
            .as_str()
            .filter(|digest| runinator_hash::is_valid_digest(digest))
            .ok_or_else(|| PREPARATION.error("BuildKit did not publish a verified image digest"))?;
        session::wait(
            registry::image_digest(config, &format!("{}@{digest}", config.registry)),
            deadline,
            &token,
        )
        .await?
    }
    .await;
    guard.cleanup().await;
    result
}

pub(crate) fn dockerfile(
    base: &str,
    runner: &str,
    plan: &PreparationPlan,
    network: bool,
    adapter_working_directory: bool,
) -> String {
    let mut text = format!(
        "# syntax=docker/dockerfile:1\nFROM {base}\nUSER 0:0\nCOPY --from={runner} /usr/local/bin/runinator-package-runner /usr/local/bin/runinator-package-runner\nRUN mkdir -p /environment\nCOPY adapter /environment/adapter\n"
    );
    for (key, value) in &plan.environment {
        text.push_str(&format!(
            "ENV {key}={}\n",
            serde_json::to_string(value).unwrap_or_default()
        ));
    }
    text.push_str(if adapter_working_directory {
        "WORKDIR /environment/adapter\n"
    } else {
        "WORKDIR /package\n"
    });
    for command in &plan.commands {
        let command = command
            .iter()
            .map(|argument| format!("'{}'", argument.replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let shell = format!("set -eu; umask 000; {command}");
        text.push_str(&format!(
            "RUN --mount=type=bind,source=package,target=/package,ro {}{}\n",
            if network { "" } else { "--network=none " },
            serde_json::to_string(&vec!["sh", "-c", &shell]).unwrap_or_default()
        ));
    }
    text.push_str("COPY package /package\nRUN chmod -R a+rX /package /environment\nWORKDIR /package\nUSER 1000:1000\n");
    text
}

fn copy_source(source: &Path, destination: &Path) -> Result<(), SendableError> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(PREPARATION.error("package source symlinks are unsupported"));
        }
        let target: PathBuf = destination.join(entry.file_name());
        if kind.is_dir() {
            copy_source(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
