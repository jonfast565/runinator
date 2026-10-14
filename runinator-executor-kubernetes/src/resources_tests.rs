//! payload isolation and Job lifecycle contracts.
use super::*;
use runinator_models::packages::{
    PackageExecutionMode, PackageExecutionPolicy, PackageRuntimeSpec,
};

fn config() -> KubernetesExecutorConfig {
    KubernetesExecutorConfig {
        namespace: "executions".into(),
        build_namespace: "builds".into(),
        registry: "registry.example/prepared".into(),
        registry_http: false,
        runner_image: "runner@sha256:abc".into(),
        builder_image: "builder@sha256:abc".into(),
        buildctl: "/bin/sh".into(),
        registry_credentials: None,
        image_pull_secret: None,
        node_selector: std::collections::BTreeMap::from([(
            "runinator.io/executor".into(),
            "true".into(),
        )]),
        pid_cap: 256,
        build_storage_mb: 16384,
        verified_limits: true,
    }
}
fn request() -> InvocationRequest {
    let mut runtime = PackageRuntimeSpec::new("python");
    runtime.execution = PackageExecutionMode::Host;
    InvocationRequest {
        execution_policy: PackageExecutionPolicy::ContainerOnly,
        package_path: "/package".into(),
        handler: "run".into(),
        runtime,
        limits: Default::default(),
        input: Default::default(),
        context: Default::default(),
        timeout_secs: 30,
    }
}
#[test]
fn invocation_has_no_retries_host_access_or_service_credentials() {
    let job = invocation_job(&config(), &request(), "prepared@sha256:abc", "effect", 30).unwrap();
    let spec = job.spec.unwrap();
    assert_eq!(spec.backoff_limit, Some(0));
    assert_eq!(spec.active_deadline_seconds, Some(30));
    let pod = spec.template.spec.unwrap();
    assert_eq!(pod.restart_policy.as_deref(), Some("Never"));
    assert_eq!(pod.automount_service_account_token, Some(false));
    let security = pod.containers[0].security_context.as_ref().unwrap();
    assert_eq!(security.read_only_root_filesystem, Some(true));
    assert_eq!(security.allow_privilege_escalation, Some(false));
    assert_eq!(
        security.capabilities.as_ref().unwrap().drop.as_deref(),
        Some(["ALL".to_string()].as_slice())
    );
    assert!(
        pod.volumes
            .unwrap()
            .iter()
            .all(|volume| volume.host_path.is_none() && volume.secret.is_none())
    );
}
#[test]
fn denied_network_has_no_egress_and_policy_belongs_to_job() {
    let mut job = invocation_job(&config(), &request(), "prepared", "effect", 30).unwrap();
    job.metadata.uid = Some("uid".into());
    let policy = network_policy(&config(), &job, false).unwrap();
    assert!(policy.spec.unwrap().egress.unwrap().is_empty());
    assert_eq!(policy.metadata.owner_references.unwrap()[0].uid, "uid");
}
#[test]
fn stricter_pid_budget_fails_before_a_cluster_client_is_created() {
    let runtime = crate::KubernetesInvocationRuntime { config: config() };
    let error = runinator_package_runtime::InvocationRuntime::invoke(
        &runtime,
        &request(),
        None,
        runinator_platform::cancellation_token::CancellationToken::new(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("stricter than"));
}

#[test]
fn preparation_context_contains_no_invocation_credentials_and_uses_shared_commands() {
    let mut request = request();
    request.context = runinator_models::json!({"request":{"credential_injections":{"environment":{"SECRET":"never-in-build"}}}});
    let job = builder_job(&config(), &request, "build", 30).unwrap();
    assert!(
        !serde_json::to_string(&job)
            .unwrap()
            .contains("never-in-build")
    );
    let plan = runinator_package_runtime::PreparationPlan {
        commands: vec![vec!["echo".into(), "a'b".into()]],
        command: vec!["command".into()],
        environment: Default::default(),
    };
    let dockerfile =
        crate::preparation::dockerfile("base@sha256:abc", "runner@sha256:def", &plan, false, false);
    assert!(dockerfile.contains("USER 0:0"));
    assert!(dockerfile.contains("--network=none"));
    assert!(dockerfile.contains("WORKDIR /package"));
    assert!(dockerfile.contains("USER 1000:1000"));
    assert!(!dockerfile.contains("never-in-build"));
}
