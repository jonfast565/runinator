use std::collections::BTreeMap;

use crate::traits::Provisioner;
use runinator_models::provisioning::NodeSpec;
use runinator_models::replicas::ReplicaKind;

#[test]
fn clone_group_deployment_renames_labels_and_injects_worker_labels() {
    use crate::kubernetes::clone_group_deployment;
    use k8s_openapi::api::apps::v1::{Deployment, DeploymentSpec};
    use k8s_openapi::api::core::v1::{Container, PodSpec, PodTemplateSpec};
    use k8s_openapi::apimachinery::pkg::apis::meta::v1::{LabelSelector, ObjectMeta};

    let base = Deployment {
        metadata: ObjectMeta {
            name: Some("worker".into()),
            resource_version: Some("123".into()),
            uid: Some("abc".into()),
            ..Default::default()
        },
        spec: Some(DeploymentSpec {
            replicas: Some(1),
            selector: LabelSelector {
                match_labels: Some([("app".to_string(), "worker".to_string())].into()),
                ..Default::default()
            },
            template: PodTemplateSpec {
                metadata: Some(ObjectMeta {
                    labels: Some([("app".to_string(), "worker".to_string())].into()),
                    ..Default::default()
                }),
                spec: Some(PodSpec {
                    containers: vec![Container {
                        name: "worker".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            },
            ..Default::default()
        }),
        status: Some(Default::default()),
    };

    let mut spec = NodeSpec::default();
    spec.labels.insert("org".into(), "acme".into());
    let cloned = clone_group_deployment(base, "org-acme-worker", 3, &spec);

    // renamed, server-identity cleared, replicas set.
    assert_eq!(cloned.metadata.name.as_deref(), Some("org-acme-worker"));
    assert!(cloned.metadata.resource_version.is_none());
    assert!(cloned.metadata.uid.is_none());
    assert!(cloned.status.is_none());
    let dspec = cloned.spec.unwrap();
    assert_eq!(dspec.replicas, Some(3));
    // the org label lands on metadata, selector, and pod template so the deployment selects its pods.
    assert_eq!(
        cloned
            .metadata
            .labels
            .unwrap()
            .get("org")
            .map(String::as_str),
        Some("acme")
    );
    assert_eq!(
        dspec
            .selector
            .match_labels
            .unwrap()
            .get("org")
            .map(String::as_str),
        Some("acme")
    );
    let container = &dspec.template.spec.unwrap().containers[0];
    let env = container.env.as_ref().unwrap();
    let labels_env = env
        .iter()
        .find(|e| e.name == "RUNINATOR_WORKER_LABELS")
        .unwrap();
    assert_eq!(labels_env.value.as_deref(), Some("org=acme"));
}

#[tokio::test]
async fn kubernetes_supported_kinds_include_webservice_and_postgres_when_configured() {
    use crate::kubernetes::KubernetesProvisioner;

    let prov = KubernetesProvisioner::new("runinator".into())
        .with_deployment(ReplicaKind::Worker, "runinator-worker")
        .with_deployment(ReplicaKind::Webservice, "runinator-ws")
        .with_stateful_set(ReplicaKind::Postgres, "runinator-postgres");

    let kinds = prov.supported_kinds();
    assert!(kinds.contains(&ReplicaKind::Worker));
    assert!(kinds.contains(&ReplicaKind::Webservice));
    assert!(kinds.contains(&ReplicaKind::Postgres));
}

#[tokio::test]
async fn kubernetes_postgres_scale_out_requires_explicit_opt_in() {
    use crate::kubernetes::KubernetesProvisioner;

    let prov = KubernetesProvisioner::new("runinator".into())
        .with_stateful_set(ReplicaKind::Postgres, "runinator-postgres");

    let err = prov
        .scale(ReplicaKind::Postgres, 2, &NodeSpec::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("postgres scale-out requires"));
}

#[test]
fn clone_without_deployment_spec_still_resets_identity_and_merges_labels() {
    use crate::kubernetes::clone_group_deployment;
    use k8s_openapi::api::apps::v1::Deployment;

    let mut base = Deployment::default();
    base.metadata.uid = Some("old-uid".into());
    base.status = Some(Default::default());
    base.metadata.labels = Some(BTreeMap::from([("pool".into(), "old".into())]));
    let mut spec = NodeSpec::default();
    spec.labels.insert("pool".into(), "new".into());
    let cloned = clone_group_deployment(base, "group", 2, &spec);
    assert!(cloned.spec.is_none());
    assert!(cloned.status.is_none());
    assert!(cloned.metadata.uid.is_none());
    assert_eq!(cloned.metadata.name.as_deref(), Some("group"));
    assert_eq!(cloned.metadata.labels.unwrap(), spec.labels);
}

#[test]
fn clone_without_pod_spec_still_sets_replicas_and_template_labels() {
    use crate::kubernetes::clone_group_deployment;
    use k8s_openapi::api::apps::v1::{Deployment, DeploymentSpec};

    let base = Deployment {
        spec: Some(DeploymentSpec::default()),
        ..Default::default()
    };
    let mut spec = NodeSpec::default();
    spec.labels.insert("pool".into(), "gpu".into());
    let cloned = clone_group_deployment(base, "group", 2, &spec);
    let deployment_spec = cloned.spec.unwrap();
    assert_eq!(deployment_spec.replicas, Some(2));
    assert_eq!(deployment_spec.selector.match_labels.unwrap(), spec.labels);
    assert_eq!(
        deployment_spec.template.metadata.unwrap().labels.unwrap(),
        spec.labels
    );
    assert!(deployment_spec.template.spec.is_none());
}
