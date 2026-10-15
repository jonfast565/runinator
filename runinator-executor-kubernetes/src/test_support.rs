use crate::KubernetesExecutorConfig;
use runinator_models::packages::{
    PackageExecutionMode, PackageExecutionPolicy, PackageRuntimeSpec,
};
use runinator_package_runtime::InvocationRequest;
pub(crate) fn config() -> KubernetesExecutorConfig {
    KubernetesExecutorConfig {
        namespace: "executions".into(),
        build_namespace: "builds".into(),
        registry: "registry.example/prepared".into(),
        registry_http: false,
        runner_image: format!("runner@sha256:{}", "a".repeat(64)),
        builder_image: format!("builder@sha256:{}", "b".repeat(64)),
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
pub(crate) fn request() -> InvocationRequest {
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
