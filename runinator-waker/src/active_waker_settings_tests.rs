use super::*;

fn settings(source: &'static str) -> SharedWakerSettings {
    Arc::new(RwLock::new(ActiveWakerSettings {
        values: WakerSettings {
            max_concurrent_wakes: 48,
            max_wake_sleep_seconds: 12,
        },
        source,
    }))
}

fn wake() -> WakeCommand {
    WakeCommand::orchestration_intent(
        chrono::Utc::now(),
        uuid::Uuid::now_v7(),
        "rework",
        uuid::Uuid::now_v7(),
    )
}

#[test]
fn wake_without_policy_preserves_process_settings() {
    let settings = settings("process");
    let before = settings.read().unwrap().clone();
    apply_server_settings(&settings, &wake());
    let active = settings.read().unwrap();
    assert_eq!(active.values, before.values);
    assert_eq!(active.source, before.source);
}

#[test]
fn matching_server_policy_still_replaces_process_source() {
    let settings = settings("process");
    let values = settings.read().unwrap().values.clone();
    let command = wake().with_waker_settings(values.clone());
    apply_server_settings(&settings, &command);
    apply_server_settings(&settings, &command);
    let active = settings.read().unwrap();
    assert_eq!(active.values, values);
    assert_eq!(active.source, "server");
}

#[test]
fn settings_attributes_preserve_base_fields_and_replace_policy_fields() {
    let settings = settings("server");
    let base = runinator_models::json!({
        "host": "relay-1",
        "max_concurrent_wakes": 1,
        "waker_settings_source": "process"
    });
    let attributes = attributes_with_waker_settings(&base, &settings);
    assert_eq!(
        attributes,
        runinator_models::json!({
            "host": "relay-1",
            "max_concurrent_wakes": 48,
            "max_wake_sleep_seconds": 12,
            "waker_settings_source": "server"
        })
    );
    assert_eq!(base["max_concurrent_wakes"], Value::from(1));
}

#[test]
fn settings_attributes_leave_non_objects_unchanged() {
    let settings = settings("process");
    for base in [
        Value::Null,
        Value::from("relay-1"),
        runinator_models::json!([1]),
    ] {
        assert_eq!(attributes_with_waker_settings(&base, &settings), base);
    }
}
