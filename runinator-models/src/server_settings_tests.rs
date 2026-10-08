use super::*;

#[test]
fn defaults_are_valid_and_every_catalog_key_resolves() {
    let settings = ServerSettings::default();
    assert!(settings.validate().is_ok());
    assert!(server_setting_catalog().iter().all(|item| match item.kind {
        ServerSettingKind::Integer => settings.integer_value(item.key).is_some(),
        ServerSettingKind::Boolean => settings.boolean_value(item.key).is_some(),
    }));
}

#[test]
fn relational_replica_windows_are_validated() {
    let mut settings = ServerSettings::default();
    settings.replicas.reap_after_seconds = settings.replicas.stale_after_seconds;
    assert!(
        settings
            .validate()
            .unwrap_err()
            .contains("reap_after_seconds")
    );
}

#[test]
fn older_policy_documents_receive_worker_defaults() {
    let settings: ServerSettings = serde_json::from_str("{}").unwrap();

    assert_eq!(settings.workers, WorkerSettings::default());
}

#[test]
fn worker_capacity_uses_the_catalog_bounds() {
    let mut settings = ServerSettings::default();
    settings.workers.max_concurrent_actions = 0;

    assert!(
        settings
            .validate()
            .unwrap_err()
            .contains("workers.max_concurrent_actions")
    );
}

#[test]
fn waker_and_engine_capacity_use_the_catalog_bounds() {
    let mut settings = ServerSettings::default();
    settings.wakers.max_concurrent_wakes = 0;
    assert!(
        settings
            .validate()
            .unwrap_err()
            .contains("wakers.max_concurrent_wakes")
    );

    let mut settings = ServerSettings::default();
    settings.background_engine.max_concurrent_ingress = 0;
    assert!(
        settings
            .validate()
            .unwrap_err()
            .contains("background_engine.max_concurrent_ingress")
    );
}

#[test]
fn older_policy_documents_receive_waker_and_engine_defaults() {
    let settings: ServerSettings = serde_json::from_str("{}").unwrap();

    assert_eq!(settings.wakers, WakerSettings::default());
    assert_eq!(
        settings.background_engine,
        BackgroundEngineSettings::default()
    );
}
