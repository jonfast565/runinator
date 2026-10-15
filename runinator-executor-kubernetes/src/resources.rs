use crate::KubernetesExecutorConfig;
use k8s_openapi::api::{batch::v1::Job, networking::v1::NetworkPolicy};
use runinator_package_runtime::InvocationRequest;
use runinator_platform::errors::SendableError;
use serde_json::{Value, json};

pub fn invocation_job(
    config: &KubernetesExecutorConfig,
    request: &InvocationRequest,
    image: &str,
    name: &str,
    seconds: u64,
) -> Result<Job, SendableError> {
    let mut pod = json!({
        "restartPolicy":"Never", "automountServiceAccountToken":false,
        "enableServiceLinks":false, "terminationGracePeriodSeconds":1,
        "nodeSelector":node_selector(config),
        "securityContext":{"runAsNonRoot":true,"runAsUser":1000,"runAsGroup":1000,"fsGroup":1000,"seccompProfile":{"type":"RuntimeDefault"}},
        "containers":[{"name":"payload","image":image,"command":["/usr/local/bin/runinator-package-runner","serve"],
            "env":[{"name":"RUNINATOR_RUNNER_FRAMED_LOGS","value":"true"},{"name":"RUNINATOR_RUNNER_LIFETIME_SECONDS","value":seconds.to_string()}],
            "securityContext":{"readOnlyRootFilesystem":true,"allowPrivilegeEscalation":false,"capabilities":{"drop":["ALL"]}},
            "resources":{"requests":{"cpu":format!("{}m", request.limits.cpu_millis.max(1)),"memory":format!("{}Mi",request.limits.memory_mb.max(1))},
                "limits":{"cpu":format!("{}m",request.limits.cpu_millis.max(1)),"memory":format!("{}Mi",request.limits.memory_mb.max(1))}},
            "volumeMounts":[{"name":"runtime","mountPath":"/runinator"},{"name":"effect","mountPath":"/effect"},
                {"name":"artifacts","mountPath":"/artifacts"},{"name":"workspace","mountPath":"/workspace"},
                {"name":"profile","mountPath":"/profile"},{"name":"scratch","mountPath":"/tmp"}]}],
        "volumes":[{"name":"runtime","emptyDir":{}},{"name":"effect","emptyDir":{}},{"name":"artifacts","emptyDir":{}},
            {"name":"workspace","emptyDir":{}},{"name":"profile","emptyDir":{}},
            {"name":"scratch","emptyDir":{"medium":"Memory","sizeLimit":format!("{}Mi",request.limits.tmp_mb.max(1))}}]
    });
    let scratch = (request.limits.tmp_mb.max(1) as u64).saturating_mul(1024 * 1024);
    let workspace = runinator_models::workspaces::WorkspaceLimits::default().max_bytes;
    let storage = scratch.saturating_mul(5).saturating_add(workspace);
    pod["containers"][0]["resources"]["requests"]["ephemeral-storage"] =
        json!(format!("{scratch}"));
    pod["containers"][0]["resources"]["limits"]["ephemeral-storage"] = json!(format!("{storage}"));
    for volume in pod["volumes"].as_array_mut().into_iter().flatten() {
        if volume["name"] == "workspace" {
            volume["emptyDir"]["sizeLimit"] = json!(format!("{workspace}"));
        } else if volume["name"] != "scratch" {
            volume["emptyDir"]["sizeLimit"] = json!(format!("{scratch}"));
        }
    }
    pull_secret(config, &mut pod);
    decode_job(
        json!({"apiVersion":"batch/v1","kind":"Job","metadata":{"name":name,"namespace":config.namespace,
        "labels":{"runinator.io/execution":name,"runinator.io/owned":"true"},"annotations":{"runinator.io/prepared-image":image,"runinator.io/invocation-identity":invocation_identity(request)?}},
        "spec":{"parallelism":1,"completions":1,"backoffLimit":0,"activeDeadlineSeconds":seconds.max(1),"ttlSecondsAfterFinished":60,
            "template":{"metadata":{"labels":{"runinator.io/execution":name,"runinator.io/owned":"true"}},"spec":pod}}}),
    )
}

pub fn builder_job(
    config: &KubernetesExecutorConfig,
    request: &InvocationRequest,
    name: &str,
    seconds: u64,
) -> Result<Job, SendableError> {
    let mut pod = json!({"restartPolicy":"Never","automountServiceAccountToken":false,"enableServiceLinks":false,"terminationGracePeriodSeconds":1,"nodeSelector":node_selector(config),
        "containers":[{"name":"builder","image":config.builder_image,
            "args":["--addr","tcp://127.0.0.1:1234","--oci-worker-no-process-sandbox"],
            "securityContext":{"runAsUser":1000,"runAsGroup":1000,"seccompProfile":{"type":"Unconfined"},"appArmorProfile":{"type":"Unconfined"}},
            "resources":{"limits":{"cpu":format!("{}m",request.limits.cpu_millis.max(1)),"memory":format!("{}Mi",request.limits.memory_mb.max(1))}},
            "volumeMounts":[{"name":"cache","mountPath":"/home/user/.local/share/buildkit"}]}],"volumes":[{"name":"cache","emptyDir":{}}]});
    let storage = format!("{}Mi", config.build_storage_mb);
    pod["containers"][0]["resources"]["limits"]["ephemeral-storage"] = json!(&storage);
    pod["volumes"][0]["emptyDir"]["sizeLimit"] = json!(&storage);
    pull_secret(config, &mut pod);
    decode_job(
        json!({"apiVersion":"batch/v1","kind":"Job","metadata":{"name":name,"namespace":config.build_namespace,"labels":{"runinator.io/owned":"true"}},
        "spec":{"parallelism":1,"completions":1,"backoffLimit":0,"activeDeadlineSeconds":seconds.max(1),"ttlSecondsAfterFinished":60,
            "template":{"metadata":{"labels":{"runinator.io/build":name}},"spec":pod}}}),
    )
}

pub fn network_policy(
    config: &KubernetesExecutorConfig,
    job: &Job,
    network: bool,
) -> Result<NetworkPolicy, SendableError> {
    let name = job.metadata.name.as_deref().unwrap_or_default();
    serde_json::from_value(json!({"apiVersion":"networking.k8s.io/v1","kind":"NetworkPolicy",
        "metadata":{"name":name,"namespace":config.namespace,"ownerReferences":[{"apiVersion":"batch/v1","kind":"Job","name":name,
            "uid":job.metadata.uid,"controller":true}]},
        "spec":{"podSelector":{"matchLabels":{"runinator.io/execution":name}},"policyTypes":["Ingress","Egress"],
            "ingress":[],"egress":if network {vec![json!({})]} else {vec![]}}}))
        .map_err(|error| crate::errors::CONFIGURATION.error(error))
}

fn pull_secret(config: &KubernetesExecutorConfig, pod: &mut Value) {
    if let Some(secret) = &config.image_pull_secret {
        pod["imagePullSecrets"] = json!([{"name":secret}]);
    }
}
fn decode_job(value: Value) -> Result<Job, SendableError> {
    serde_json::from_value(value).map_err(|error| crate::errors::CONFIGURATION.error(error))
}

#[cfg(test)]
#[path = "resources_tests.rs"]
mod tests;

pub(crate) fn node_selector(
    config: &KubernetesExecutorConfig,
) -> std::collections::BTreeMap<String, String> {
    let mut selector = config.node_selector.clone();
    selector.insert("kubernetes.io/os".into(), "linux".into());
    selector
        .entry("kubernetes.io/arch".into())
        .or_insert_with(|| {
            if std::env::consts::ARCH == "aarch64" {
                "arm64"
            } else {
                "amd64"
            }
            .into()
        });
    selector
}

fn invocation_identity(request: &InvocationRequest) -> Result<String, SendableError> {
    let mut context = serde_json::to_value(&request.context)?;
    if let Some(context) = context.as_object_mut() {
        context.remove("request"); // effect-private host paths change on redelivery.
    }
    Ok(runinator_hash::sha256_hex(&serde_json::to_vec(&json!({
        "handler":request.handler,"runtime":request.runtime,"limits":request.limits,
        "input":request.input,"context":context,"policy":request.execution_policy
    }))?))
}
