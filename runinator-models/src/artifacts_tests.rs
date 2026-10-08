use super::*;

#[test]
fn splits_rooted_and_namespaced_paths() {
    let rooted = ArtifactPath::from_qualified("reconcile");
    assert_eq!(rooted.namespace, None);
    assert_eq!(rooted.key, "reconcile");

    let namespaced = ArtifactPath::from_qualified("acme.billing.reconcile");
    assert_eq!(namespaced.namespace.as_deref(), Some("acme.billing"));
    assert_eq!(namespaced.key, "reconcile");
    assert_eq!(namespaced.qualified(), "acme.billing.reconcile");
}
