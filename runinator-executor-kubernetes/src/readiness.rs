use crate::{
    KubernetesExecutorConfig,
    errors::{API, LIMITS},
    job_guard::JobGuard,
    resources, session,
};
use k8s_openapi::api::{
    batch::v1::Job,
    core::v1::{Endpoints, Pod, Service},
    networking::v1::NetworkPolicy,
};
use kube::{
    Api, Client,
    api::{Patch, PatchParams, PostParams},
};
use runinator_models::packages::{
    PackageExecutionPolicy, PackageResourceLimits, PackageRuntimeSpec,
};
use runinator_package_runtime::InvocationRequest;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
static VERIFIED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn verify(config: &KubernetesExecutorConfig) -> Result<(), SendableError> {
    config.validate()?;
    let identity = format!(
        "{}:{}:{}:{:?}",
        config.namespace, config.runner_image, config.pid_cap, config.node_selector
    );
    if VERIFIED
        .lock()
        .ok()
        .and_then(|value| value.clone())
        .is_some_and(|(key, time)| key == identity && time.elapsed() < Duration::from_secs(60))
    {
        return Ok(());
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| API.error(error))?
        .block_on(probe(config))?;
    if let Ok(mut value) = VERIFIED.lock() {
        *value = Some((identity, Instant::now()));
    }
    Ok(())
}

async fn probe(config: &KubernetesExecutorConfig) -> Result<(), SendableError> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let token = CancellationToken::new();
    let client = Client::try_default()
        .await
        .map_err(|error| API.error(error))?;
    let services: Api<Service> = Api::namespaced(client.clone(), &config.namespace);
    let endpoints: Api<Endpoints> = Api::namespaced(client.clone(), &config.namespace);
    let service = session::bounded(
        services.get("runinator-executor-network-probe"),
        deadline,
        &token,
    )
    .await?;
    let endpoints = session::bounded(
        endpoints.get("runinator-executor-network-probe"),
        deadline,
        &token,
    )
    .await?;
    if !endpoints
        .subsets
        .unwrap_or_default()
        .iter()
        .any(|set| !set.addresses.as_ref().is_none_or(Vec::is_empty))
    {
        return Err(LIMITS.error("network probe has no ready endpoint"));
    }
    let ip = service
        .spec
        .and_then(|spec| spec.cluster_ip)
        .ok_or_else(|| LIMITS.error("network probe service has no IP"))?;
    let address = if ip.contains(':') {
        format!("[{ip}]:8080")
    } else {
        format!("{ip}:8080")
    };
    let jobs: Api<Job> = Api::namespaced(client.clone(), &config.namespace);
    let pods: Api<Pod> = Api::namespaced(client.clone(), &config.namespace);
    let policies: Api<NetworkPolicy> = Api::namespaced(client, &config.namespace);
    let name = format!("runinator-probe-{}", uuid::Uuid::new_v4().simple());
    let request = InvocationRequest {
        execution_policy: PackageExecutionPolicy::ContainerOnly,
        package_path: "/package".into(),
        handler: "probe".into(),
        runtime: PackageRuntimeSpec::new("custom"),
        limits: PackageResourceLimits {
            pids: config.pid_cap as i64,
            memory_mb: 512,
            cpu_millis: 1000,
            ..Default::default()
        },
        input: Default::default(),
        context: Default::default(),
        timeout_secs: 30,
    };
    let job = resources::invocation_job(config, &request, &config.runner_image, &name, 30)?;
    let expected_job = job.clone();
    let job = session::bounded(jobs.create(&PostParams::default(), &job), deadline, &token).await?;
    let mut guard = JobGuard {
        api: jobs,
        uid: job.metadata.uid.clone(),
        name: Some(name.clone()),
    };
    let result = async {
        crate::job_validation::job(&expected_job, &job, 30)?;
        let policy = resources::network_policy(config, &job, true)?;
        session::bounded(
            policies.create(&PostParams::default(), &policy),
            deadline,
            &token,
        )
        .await?;
        let pod = session::wait_pod(&pods, &job, deadline, &token).await?;
        let pod = pod
            .metadata
            .name
            .ok_or_else(|| LIMITS.error("probe pod has no name"))?;
        let scratch = tempfile::tempdir()?;
        let output = scratch.path().join("probe");
        let command = |mode: &str, value: &str| {
            vec![
                "/usr/local/bin/runinator-package-runner".into(),
                mode.into(),
                value.into(),
            ]
        };
        crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token)
            .run(
                &command("probe-network-allowed", &address),
                None,
                &output,
                65536,
            )
            .await?;
        crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token)
            .run(
                &command("probe-pids", &config.pid_cap.to_string()),
                None,
                &output,
                65536,
            )
            .await?;
        let denied = resources::network_policy(config, &job, false)?;
        session::bounded(
            policies.patch(
                &name,
                &PatchParams::default(),
                &Patch::Merge(serde_json::to_value(&denied)?),
            ),
            deadline,
            &token,
        )
        .await?;
        loop {
            session::check(deadline, &token)?;
            if crate::exec_session::ExecSession::new(&pods, &pod, deadline, &token)
                .run(&command("probe-network", &address), None, &output, 65536)
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(())
    }
    .await;
    guard.cleanup().await;
    result
}

pub(crate) async fn ensure_network_denied(
    client: Client,
    config: &KubernetesExecutorConfig,
    pods: &Api<Pod>,
    pod: &str,
    output: &std::path::Path,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<(), SendableError> {
    let services: Api<Service> = Api::namespaced(client, &config.namespace);
    let ip = session::bounded(
        services.get("runinator-executor-network-probe"),
        deadline,
        token,
    )
    .await?
    .spec
    .and_then(|spec| spec.cluster_ip)
    .ok_or_else(|| LIMITS.error("network probe service has no IP"))?;
    let address = if ip.contains(':') {
        format!("[{ip}]:8080")
    } else {
        format!("{ip}:8080")
    };
    loop {
        session::check(deadline, token)?;
        let command = vec![
            "/usr/local/bin/runinator-package-runner".into(),
            "probe-network".into(),
            address.clone(),
        ];
        if crate::exec_session::ExecSession::new(pods, pod, deadline, token)
            .run(&command, None, output, 65536)
            .await
            .is_ok()
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
