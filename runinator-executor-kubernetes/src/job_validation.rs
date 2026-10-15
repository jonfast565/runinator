use crate::errors::API;
use k8s_openapi::api::{batch::v1::Job, core::v1::Pod, networking::v1::NetworkPolicy};
use runinator_platform::errors::SendableError;
use serde_json::{Value, json};

/// recovered resources must preserve the complete execution boundary before credentials are staged.
pub(crate) fn job(expected: &Job, existing: &Job, max_seconds: u64) -> Result<(), SendableError> {
    let reject = || API.error("existing invocation Job does not match this effect attempt");
    let expected_spec = expected.spec.as_ref().ok_or_else(reject)?;
    let spec = existing.spec.as_ref().ok_or_else(reject)?;
    if existing.metadata.uid.as_deref().is_none_or(str::is_empty)
        || existing.metadata.deletion_timestamp.is_some()
        || existing.metadata.name != expected.metadata.name
        || existing.metadata.namespace != expected.metadata.namespace
        || !contains_labels(&existing.metadata.labels, &expected.metadata.labels)
        || existing.metadata.annotations != expected.metadata.annotations
        || spec.parallelism != Some(1)
        || spec.completions != Some(1)
        || spec.backoff_limit != Some(0)
        || spec.suspend == Some(true)
        || spec
            .active_deadline_seconds
            .is_none_or(|value| value <= 0 || value as u64 > max_seconds)
        || spec
            .ttl_seconds_after_finished
            .is_none_or(|value| !(0..=60).contains(&value))
        || spec.pod_failure_policy.is_some()
        || spec.success_policy.is_some()
        || spec
            .completion_mode
            .as_deref()
            .is_some_and(|mode| mode != "NonIndexed")
        || !contains_labels(
            &spec
                .template
                .metadata
                .as_ref()
                .and_then(|meta| meta.labels.clone()),
            &expected_spec
                .template
                .metadata
                .as_ref()
                .and_then(|meta| meta.labels.clone()),
        )
    {
        return Err(reject());
    }
    let mut wanted = serde_json::to_value(&expected_spec.template.spec)?;
    let mut actual = serde_json::to_value(&spec.template.spec)?;
    normalize_pod(&mut wanted, expected_spec.active_deadline_seconds)?;
    normalize_pod(&mut actual, spec.active_deadline_seconds)?;
    if actual != wanted {
        return Err(reject());
    }
    Ok(())
}

fn normalize_pod(pod: &mut Value, seconds: Option<i64>) -> Result<(), SendableError> {
    // tolerate Kubernetes defaults only; extra mounts, sidecars, env and privilege fields fail closed.
    for (key, value) in [
        ("dnsPolicy", json!("ClusterFirst")),
        ("schedulerName", json!("default-scheduler")),
        ("serviceAccountName", json!("default")),
        ("serviceAccount", json!("default")),
        ("hostNetwork", json!(false)),
        ("hostPID", json!(false)),
        ("hostIPC", json!(false)),
        ("securityContext", json!({})),
    ] {
        if pod.get(key) == Some(&value)
            && let Some(object) = pod.as_object_mut()
        {
            object.remove(key);
        }
    }
    for container in pod["containers"].as_array_mut().into_iter().flatten() {
        for (key, value) in [
            ("imagePullPolicy", json!("IfNotPresent")),
            ("terminationMessagePath", json!("/dev/termination-log")),
            ("terminationMessagePolicy", json!("File")),
        ] {
            if container.get(key) == Some(&value)
                && let Some(object) = container.as_object_mut()
            {
                object.remove(key);
            }
        }
        for variable in container["env"].as_array_mut().into_iter().flatten() {
            if variable["name"] == "RUNINATOR_RUNNER_LIFETIME_SECONDS" {
                if variable["value"]
                    .as_str()
                    .and_then(|value| value.parse::<i64>().ok())
                    != seconds
                {
                    return Err(API.error("runner lifetime does not match Job deadline"));
                }
                variable["value"] = json!("remaining-deadline");
            }
        }
    }
    normalize_quantities(pod)?;
    Ok(())
}

fn contains_labels(
    actual: &Option<std::collections::BTreeMap<String, String>>,
    expected: &Option<std::collections::BTreeMap<String, String>>,
) -> bool {
    expected
        .iter()
        .flatten()
        .all(|(key, value)| actual.as_ref().and_then(|labels| labels.get(key)) == Some(value))
}

pub(crate) fn network_policy(
    expected: &NetworkPolicy,
    actual: &NetworkPolicy,
) -> Result<(), SendableError> {
    let normalize = |policy: &NetworkPolicy| {
        let mut spec = policy.spec.clone();
        if let Some(spec) = &mut spec {
            if spec.ingress.as_ref().is_some_and(Vec::is_empty) {
                spec.ingress = None;
            }
            if spec.egress.as_ref().is_some_and(Vec::is_empty) {
                spec.egress = None;
            }
        }
        spec
    };
    if actual.metadata.deletion_timestamp.is_some()
        || actual.metadata.name != expected.metadata.name
        || actual.metadata.namespace != expected.metadata.namespace
        || actual.metadata.owner_references != expected.metadata.owner_references
        || normalize(actual) != normalize(expected)
    {
        return Err(API.error("existing executor NetworkPolicy has conflicting ownership or rules"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "job_validation_tests.rs"]
mod tests;

pub(crate) fn pod(job: &Job, pod: &Pod) -> Result<(), SendableError> {
    let spec = job
        .spec
        .as_ref()
        .ok_or_else(|| API.error("Job spec is missing"))?;
    let mut expected = serde_json::to_value(&spec.template.spec)?;
    let mut actual = serde_json::to_value(&pod.spec)?;
    if let Some(object) = actual.as_object_mut() {
        object.remove("nodeName");
        if object.get("priority") == Some(&json!(0)) {
            object.remove("priority");
        }
        if object.get("preemptionPolicy") == Some(&json!("PreemptLowerPriority")) {
            object.remove("preemptionPolicy");
        }
        if let Some(tolerations) = object.get_mut("tolerations").and_then(Value::as_array_mut) {
            tolerations.retain(|value| !["node.kubernetes.io/not-ready", "node.kubernetes.io/unreachable"].iter().any(|key|
                value == &json!({"key":key,"operator":"Exists","effect":"NoExecute","tolerationSeconds":300})
            ));
            if tolerations.is_empty() {
                object.remove("tolerations");
            }
        }
    }
    normalize_pod(&mut expected, spec.active_deadline_seconds)?;
    normalize_pod(&mut actual, spec.active_deadline_seconds)?;
    if actual != expected {
        return Err(API.error("executor Pod does not preserve its Job's isolation boundary"));
    }
    Ok(())
}

fn normalize_quantities(pod: &mut Value) -> Result<(), SendableError> {
    for container in pod["containers"].as_array_mut().into_iter().flatten() {
        if let Some(resources) = container
            .get_mut("resources")
            .and_then(Value::as_object_mut)
        {
            let limits = resources
                .get("limits")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let requests = resources.entry("requests").or_insert_with(|| json!({}));
            if let Some(requests) = requests.as_object_mut() {
                for (key, value) in limits {
                    requests.entry(key).or_insert(value);
                }
            }
            for values in resources.values_mut() {
                for value in values
                    .as_object_mut()
                    .into_iter()
                    .flat_map(|object| object.values_mut())
                {
                    normalize_quantity(value)?;
                }
            }
        }
    }
    for volume in pod["volumes"].as_array_mut().into_iter().flatten() {
        if let Some(value) = volume.pointer_mut("/emptyDir/sizeLimit") {
            normalize_quantity(value)?;
        }
    }
    Ok(())
}

// compare the exact integer forms emitted by Kubernetes, including canonical CPU and storage units.
fn normalize_quantity(value: &mut Value) -> Result<(), SendableError> {
    let text = value
        .as_str()
        .ok_or_else(|| API.error("invalid executor resource quantity"))?;
    let suffix_at = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    let (amount, suffix) = text.split_at(suffix_at);
    let multiplier: u128 = match suffix {
        "m" => 1,
        "" => 1000,
        "k" => 1_000_000,
        "M" => 1_000_000_000,
        "G" => 1_000_000_000_000,
        "T" => 1_000_000_000_000_000,
        "P" => 1_000_000_000_000_000_000,
        "E" => 1_000_000_000_000_000_000_000,
        "Ki" => 1000 << 10,
        "Mi" => 1000 << 20,
        "Gi" => 1000 << 30,
        "Ti" => 1000 << 40,
        "Pi" => 1000 << 50,
        "Ei" => 1000 << 60,
        _ => return Err(API.error("unsupported executor resource quantity")),
    };
    let amount = amount
        .parse::<u128>()
        .ok()
        .and_then(|amount| amount.checked_mul(multiplier))
        .ok_or_else(|| API.error("executor resource quantity overflow"))?;
    *value = json!(amount.to_string());
    Ok(())
}
