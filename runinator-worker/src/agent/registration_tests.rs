use super::*;

#[test]
fn stable_instance_label_is_reserved_and_shared_by_routing_surfaces() {
    let configured = BTreeMap::from([
        ("pool".into(), "local".into()),
        (
            runinator_models::workspaces::WORKSPACE_INSTANCE_LABEL.into(),
            "caller-cannot-override".into(),
        ),
    ]);
    let labels = routing_labels(&configured, "worker-a");
    assert_eq!(labels.get("pool").map(String::as_str), Some("local"));
    assert_eq!(
        labels
            .get(runinator_models::workspaces::WORKSPACE_INSTANCE_LABEL)
            .map(String::as_str),
        Some("worker-a")
    );
}
