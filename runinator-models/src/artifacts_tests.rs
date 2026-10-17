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

#[test]
fn revision_selector_round_trips_numbers_and_latest() {
    let pinned: RevisionSelector = serde_json::from_str("7").unwrap();
    assert_eq!(pinned, RevisionSelector::Pinned(7));
    assert_eq!(serde_json::to_string(&pinned).unwrap(), "7");

    let latest: RevisionSelector = serde_json::from_str("\"latest\"").unwrap();
    assert_eq!(latest, RevisionSelector::Latest);
    assert_eq!(serde_json::to_string(&latest).unwrap(), "\"latest\"");
    assert_eq!(latest.to_string(), "latest");

    assert!(serde_json::from_str::<RevisionSelector>("\"newest\"").is_err());
}
