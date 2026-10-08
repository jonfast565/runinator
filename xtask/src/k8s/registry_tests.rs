use super::{RegistryLocation, release_key, tags_to_prune};
use std::collections::HashSet;

fn tags(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[test]
fn release_key_accepts_only_timestamped_semver_deploy_tags() {
    assert!(release_key("0.5.542-kube-20260830010203").is_some());
    assert!(release_key("kube-20260830010203").is_some());
    assert!(release_key("latest").is_none());
    assert!(release_key("0.5.542").is_none());
    assert!(release_key("0.5-kube-20260830010203").is_none());
    assert!(release_key("0.5.542-kube-not-a-date").is_none());
}

#[test]
fn pruning_keeps_the_newest_configured_number_and_ignores_custom_tags() {
    let input = tags(&[
        "latest",
        "kube-20260828000000",
        "0.5.9-kube-20260829000000",
        "0.5.10-kube-20260830000000",
        "0.5.11-kube-20260831000000",
        "manual",
    ]);
    assert_eq!(
        tags_to_prune(&input, 2),
        HashSet::from([
            "kube-20260828000000".to_string(),
            "0.5.9-kube-20260829000000".to_string()
        ])
    );
}

#[test]
fn local_registry_path_becomes_a_repository_prefix() {
    let location = RegistryLocation::parse("localhost:5000/team/runinator/").unwrap();
    assert_eq!(location.api_base.as_str(), "http://localhost:5000/");
    assert_eq!(
        location.repository("runinator-ws"),
        "team/runinator/runinator-ws"
    );
    assert_eq!(
        location
            .endpoint("team/runinator/runinator-ws", "tags", Some("list"))
            .as_str(),
        "http://localhost:5000/v2/team/runinator/runinator-ws/tags/list"
    );
}
