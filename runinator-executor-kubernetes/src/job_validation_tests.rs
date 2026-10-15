use super::*;
use crate::{
    resources,
    test_support::{config, request},
};

fn fixture() -> Job {
    let mut job =
        resources::invocation_job(&config(), &request(), "image@sha256:abc", "invocation", 30)
            .unwrap();
    job.metadata.uid = Some("owned-uid".into());
    job
}

#[test]
fn recovery_accepts_api_defaults_and_a_shorter_remaining_deadline() {
    let expected =
        resources::invocation_job(&config(), &request(), "image@sha256:abc", "invocation", 10)
            .unwrap();
    let mut actual = serde_json::to_value(fixture()).unwrap();
    let pod = &mut actual["spec"]["template"]["spec"];
    pod["dnsPolicy"] = json!("ClusterFirst");
    pod["schedulerName"] = json!("default-scheduler");
    pod["serviceAccountName"] = json!("default");
    pod["containers"][0]["imagePullPolicy"] = json!("IfNotPresent");
    pod["containers"][0]["terminationMessagePolicy"] = json!("File");
    pod["containers"][0]["terminationMessagePath"] = json!("/dev/termination-log");
    job(&expected, &serde_json::from_value(actual).unwrap(), 30).unwrap();
}

#[test]
fn recovery_rejects_privilege_mount_resource_and_identity_changes() {
    let expected = fixture();
    for (pointer, value) in [
        (
            "/spec/template/spec/automountServiceAccountToken",
            json!(true),
        ),
        ("/spec/template/spec/hostNetwork", json!(true)),
        (
            "/spec/template/spec/containers/0/securityContext/privileged",
            json!(true),
        ),
        (
            "/spec/template/spec/containers/0/securityContext/readOnlyRootFilesystem",
            json!(false),
        ),
        (
            "/spec/template/spec/containers/0/resources/limits/memory",
            json!("128Gi"),
        ),
        (
            "/spec/template/spec/containers/0/env/0/value",
            json!("false"),
        ),
        (
            "/spec/template/spec/volumes/0/hostPath",
            json!({"path":"/"}),
        ),
        (
            "/spec/template/spec/containers/0/volumeMounts/0/mountPath",
            json!("/host"),
        ),
        ("/spec/parallelism", json!(2)),
        ("/spec/activeDeadlineSeconds", json!(3600)),
        ("/metadata/uid", json!("")),
    ] {
        let mut actual = serde_json::to_value(&expected).unwrap();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        actual.pointer_mut(parent).unwrap()[key] = value;
        assert!(
            job(&expected, &serde_json::from_value(actual).unwrap(), 30).is_err(),
            "{pointer}"
        );
    }
    let mut different = request();
    different.input = runinator_models::json!({"different":"payload"});
    let mut actual =
        resources::invocation_job(&config(), &different, "image@sha256:abc", "invocation", 30)
            .unwrap();
    actual.metadata.uid = Some("owned-uid".into());
    assert!(job(&expected, &actual, 30).is_err());
}

#[test]
fn conflicting_network_policy_is_never_accepted() {
    let expected = resources::network_policy(&config(), &fixture(), false).unwrap();
    network_policy(&expected, &expected).unwrap();
    let mut omitted = expected.clone();
    omitted.spec.as_mut().unwrap().ingress = None;
    omitted.spec.as_mut().unwrap().egress = None;
    network_policy(&expected, &omitted).unwrap();
    let allowed = resources::network_policy(&config(), &fixture(), true).unwrap();
    assert!(network_policy(&expected, &allowed).is_err());
    let mut foreign = expected.clone();
    foreign.metadata.owner_references.as_mut().unwrap()[0].uid = "other-uid".into();
    assert!(network_policy(&expected, &foreign).is_err());
}

#[test]
fn pod_admission_cannot_add_a_sidecar_or_enable_host_access() {
    let job = fixture();
    let mut actual = Pod {
        spec: job.spec.as_ref().unwrap().template.spec.clone(),
        ..Default::default()
    };
    actual.spec.as_mut().unwrap().node_name = Some("scheduled-node".into());
    pod(&job, &actual).unwrap();
    actual.spec.as_mut().unwrap().host_network = Some(true);
    assert!(pod(&job, &actual).is_err());
    actual.spec.as_mut().unwrap().host_network = None;
    let extra = actual.spec.as_ref().unwrap().containers[0].clone();
    actual.spec.as_mut().unwrap().containers.push(extra);
    assert!(pod(&job, &actual).is_err());
}

#[test]
fn server_quantity_canonicalization_and_builder_requests_are_equivalent() {
    let mut request = request();
    request.limits.cpu_millis = 1000;
    request.limits.memory_mb = 1024;
    let mut expected = resources::builder_job(&config(), &request, "build", 30).unwrap();
    expected.metadata.uid = Some("uid".into());
    let mut actual = serde_json::to_value(&expected).unwrap();
    actual["spec"]["template"]["spec"]["containers"][0]["resources"]["limits"]["cpu"] = json!("1");
    actual["spec"]["template"]["spec"]["containers"][0]["resources"]["limits"]["memory"] =
        json!("1Gi");
    job(
        &expected,
        &serde_json::from_value(actual.clone()).unwrap(),
        30,
    )
    .unwrap();
    let mut pod: Pod =
        serde_json::from_value(json!({"spec":actual["spec"]["template"]["spec"]})).unwrap();
    let container = &mut pod.spec.as_mut().unwrap().containers[0];
    container.resources.as_mut().unwrap().requests =
        container.resources.as_ref().unwrap().limits.clone();
    super::pod(&expected, &pod).unwrap();
    pod.spec.as_mut().unwrap().containers[0]
        .resources
        .as_mut()
        .unwrap()
        .limits
        .as_mut()
        .unwrap()
        .insert(
            "cpu".into(),
            k8s_openapi::apimachinery::pkg::api::resource::Quantity("2".into()),
        );
    assert!(super::pod(&expected, &pod).is_err());
}
