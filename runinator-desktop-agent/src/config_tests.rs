use super::AgentConfig;

#[test]
fn defaults_have_no_editable_identity_labels() {
    assert!(AgentConfig::default().extra_labels.is_empty());
}

#[test]
fn missing_labels_have_no_editable_identity_labels() {
    let config: AgentConfig = serde_json::from_value(serde_json::json!({
        "service_url": "http://127.0.0.1:8080/",
        "sandbox_root": ""
    }))
    .unwrap();

    assert!(config.extra_labels.is_empty());
}

#[test]
fn legacy_identity_labels_are_removed_without_touching_custom_labels() {
    let mut config = AgentConfig {
        extra_labels: vec![
            "runner=creds-sync".to_string(),
            "pool=remote".to_string(),
            "zone=home".to_string(),
        ],
        ..AgentConfig::default()
    };

    super::normalize_extra_labels(&mut config);

    assert_eq!(config.extra_labels, ["zone=home"]);
}
