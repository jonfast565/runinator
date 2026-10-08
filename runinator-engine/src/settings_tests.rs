use runinator_models::settings::SettingKind;
use runinator_models::value::Value;
use runinator_store::{DatabaseImpl, roles::SettingStore};

use super::{
    ServerSettingsHandle, decode_config_schema, decode_config_value, decode_secret,
    load_persisted_server_settings, load_profile_transition, load_server_settings,
    save_profile_transition, save_server_settings, validate_and_encode,
    validate_and_encode_with_expiry,
};

#[tokio::test]
async fn profile_transition_round_trips_as_durable_control_state() {
    use runinator_models::operating_profile::{
        OperatingProfile, ProfileTransition, ProfileTransitionState,
    };

    let path = std::env::temp_dir().join(format!(
        "runinator-profile-transition-{}.db",
        uuid::Uuid::new_v4()
    ));
    let db = runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
        .await
        .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let transition = ProfileTransition {
        id: uuid::Uuid::now_v7(),
        source: OperatingProfile::Team,
        target: OperatingProfile::Personal,
        state: ProfileTransitionState::Draining,
        started_at: chrono::Utc::now(),
        blocker_count: 2,
        message: Some("waiting for current work".into()),
    };

    assert!(load_profile_transition(&db).await.unwrap().is_none());
    save_profile_transition(&db, &transition).await.unwrap();
    assert_eq!(
        load_profile_transition(&db).await.unwrap(),
        Some(transition)
    );
}

// the schema pinned in a config slot's stored bytes, mirroring how the handler reuses it on a
// value-only update.
fn pinned_schema(bytes: &[u8]) -> Option<Value> {
    decode_config_schema(bytes)
}

#[tokio::test]
async fn server_settings_round_trip_as_one_validated_policy() {
    let path = std::env::temp_dir().join(format!(
        "runinator-server-settings-{}.db",
        uuid::Uuid::new_v4()
    ));
    let db = runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
        .await
        .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let mut settings = runinator_models::server_settings::ServerSettings::default();
    settings.orchestration.workflow_vm_poll_interval_ms = 500;
    settings.notifications.delivery_timeout_seconds = 45;
    settings.archiver.interval_seconds = 120;
    settings.archiver.dry_run = true;
    assert!(load_persisted_server_settings(&db).await.unwrap().is_none());
    save_server_settings(&db, &settings).await.unwrap();

    assert_eq!(load_server_settings(&db).await.unwrap(), settings);
    assert_eq!(
        load_persisted_server_settings(&db).await.unwrap(),
        Some(settings)
    );
}

#[tokio::test]
async fn server_settings_handle_preserves_process_fallback_until_policy_is_saved() {
    let path = std::env::temp_dir().join(format!(
        "runinator-server-settings-handle-{}.db",
        uuid::Uuid::new_v4()
    ));
    let db = runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
        .await
        .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let handle = ServerSettingsHandle::load(&db).await.unwrap();
    assert!(!handle.configured());

    let mut settings = runinator_models::server_settings::ServerSettings::default();
    settings.background_engine.max_concurrent_ingress = 24;
    settings.wakers.max_concurrent_wakes = 48;
    save_server_settings(&db, &settings).await.unwrap();
    handle.refresh(&db).await.unwrap();

    assert!(handle.configured());
    assert_eq!(
        handle.current().background_engine.max_concurrent_ingress,
        24
    );
    assert_eq!(handle.current().wakers.max_concurrent_wakes, 48);
}

#[test]
fn secret_must_be_a_non_empty_string() {
    assert!(
        validate_and_encode(SettingKind::Secret, "s", "n", &Value::from(7), None, None).is_err()
    );
    assert!(
        validate_and_encode(
            SettingKind::Secret,
            "s",
            "n",
            &Value::String(String::new()),
            None,
            None,
        )
        .is_err()
    );
    // a whitespace-only value does not satisfy a required secret.
    assert!(
        validate_and_encode(
            SettingKind::Secret,
            "s",
            "n",
            &Value::String("   ".into()),
            None,
            None,
        )
        .is_err()
    );
    let bytes = validate_and_encode(
        SettingKind::Secret,
        "s",
        "n",
        &Value::String("tok".into()),
        None,
        None,
    )
    .unwrap();
    assert!(bytes.starts_with(b"runinator-secret:v1:"));
    assert_eq!(decode_secret(&bytes).unwrap().value, "tok");
}

#[test]
fn secret_expiry_is_stored_with_the_value() {
    let expires_at = "2026-09-01T12:00:00Z".parse().unwrap();
    let bytes = validate_and_encode_with_expiry(
        SettingKind::Secret,
        "s",
        "n",
        &Value::String("tok".into()),
        None,
        None,
        Some(expires_at),
    )
    .unwrap();
    let stored = decode_secret(&bytes).unwrap();
    assert_eq!(stored.value, "tok");
    assert_eq!(stored.expires_at, Some(expires_at));
}

#[test]
fn config_rejects_secret_expiry_metadata() {
    let expires_at = "2026-09-01T12:00:00Z".parse().unwrap();
    let error = validate_and_encode_with_expiry(
        SettingKind::Config,
        "api",
        "url",
        &Value::String("https://example.com".into()),
        None,
        None,
        Some(expires_at),
    )
    .unwrap_err();
    assert!(error.contains("cannot carry secret expiry metadata"));
}

#[test]
fn config_infers_schema_from_value_when_undeclared() {
    // first write with no schema infers one from the value and persists it.
    let bytes = validate_and_encode(
        SettingKind::Config,
        "api",
        "url",
        &Value::String("https://x".into()),
        None,
        None,
    )
    .unwrap();
    let stored = pinned_schema(&bytes);

    // a value of the same inferred type is accepted against the pinned schema.
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "api",
            "url",
            &Value::String("https://y".into()),
            None,
            stored.as_ref(),
        )
        .is_ok()
    );

    // a value that contradicts the inferred type is rejected.
    let err = validate_and_encode(
        SettingKind::Config,
        "api",
        "url",
        &Value::from(7),
        None,
        stored.as_ref(),
    )
    .unwrap_err();
    assert!(err.contains("does not match schema"), "{err}");
}

#[test]
fn config_object_shape_can_evolve_but_known_fields_type_check() {
    // first write infers an open struct from the object's fields.
    let bytes = validate_and_encode(
        SettingKind::Config,
        "svc",
        "options",
        &runinator_models::json!({ "url": "https://x", "retries": 3 }),
        None,
        None,
    )
    .unwrap();
    let stored = pinned_schema(&bytes);

    // adding and dropping fields is allowed (shape can evolve).
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "svc",
            "options",
            &runinator_models::json!({ "url": "https://y", "timeout": 30 }),
            None,
            stored.as_ref(),
        )
        .is_ok()
    );

    // a known field with the wrong type is still rejected.
    let err = validate_and_encode(
        SettingKind::Config,
        "svc",
        "options",
        &runinator_models::json!({ "url": "https://y", "retries": "lots" }),
        None,
        stored.as_ref(),
    )
    .unwrap_err();
    assert!(err.contains("does not match schema"), "{err}");
}

#[test]
fn config_validates_value_against_schema() {
    let schema = runinator_models::json!({ "type": "string" });

    // a mismatching value is rejected.
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "api",
            "url",
            &Value::from(7),
            Some(&schema),
            None,
        )
        .is_err()
    );

    // a matching value encodes, and round-trips back through decode.
    let value = Value::String("https://x".into());
    let bytes = validate_and_encode(
        SettingKind::Config,
        "api",
        "url",
        &value,
        Some(&schema),
        None,
    )
    .unwrap();
    assert_eq!(decode_config_value(&bytes), value);
}

#[test]
fn config_reuses_stored_schema_on_value_only_update() {
    let schema = runinator_models::json!({ "type": "integer" });

    // first write declares and persists the schema.
    let bytes = validate_and_encode(
        SettingKind::Config,
        "tuning",
        "retries",
        &Value::from(3),
        Some(&schema),
        None,
    )
    .unwrap();
    let stored = pinned_schema(&bytes);

    // a later value-only update reuses the stored schema and still type-checks.
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "tuning",
            "retries",
            &Value::from(5),
            None,
            stored.as_ref(),
        )
        .is_ok()
    );
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "tuning",
            "retries",
            &Value::String("five".into()),
            None,
            stored.as_ref(),
        )
        .is_err()
    );
}

#[test]
fn config_decoding_preserves_legacy_and_envelope_formats() {
    for (bytes, expected) in [
        (b"plain text".as_slice(), Value::from("plain text")),
        (b"\xff".as_slice(), Value::from("\u{fffd}")),
        (
            br#"[1,true,null]"#.as_slice(),
            runinator_models::json!([1, true, null]),
        ),
        (
            br#"{"value":7}"#.as_slice(),
            runinator_models::json!({"value":7}),
        ),
    ] {
        assert_eq!(decode_config_value(bytes), expected);
        assert_eq!(decode_config_schema(bytes), None);
    }
    let bytes = br#"{"value":7,"schema":{"type":"integer"},"extra":true}"#;
    assert_eq!(decode_config_value(bytes), Value::from(7));
    assert_eq!(
        decode_config_schema(bytes),
        Some(runinator_models::json!({"type":"integer"}))
    );
    assert_eq!(
        super::stored_config_type(bytes),
        Some(runinator_models::types::RuninatorType::Integer)
    );
}

#[test]
fn stored_server_settings_keep_invalid_data_errors() {
    let cipher = super::settings_cipher();
    for (plaintext, message) in [
        (
            br#"{"background_engine":{"max_concurrent_ingress":"invalid"}}"#.as_slice(),
            "stored server settings are invalid:",
        ),
        (
            br#"{"background_engine":{"max_concurrent_ingress":0}}"#.as_slice(),
            "max_concurrent_ingress",
        ),
    ] {
        let error = super::decode_server_settings(&cipher.encrypt(plaintext)).unwrap_err();
        let error = error.downcast_ref::<std::io::Error>().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[tokio::test]
async fn settings_refresh_keeps_its_injected_cipher() {
    let path = std::env::temp_dir().join(format!(
        "runinator-injected-settings-{}.db",
        uuid::Uuid::new_v4()
    ));
    let db = runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
        .await
        .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let cipher = runinator_secrets::secret_cipher::SecretCipher::new("isolated-settings-key");
    let handle = ServerSettingsHandle::load_with_cipher(&db, cipher.clone())
        .await
        .unwrap();
    let mut settings = runinator_models::server_settings::ServerSettings::default();
    settings.background_engine.max_concurrent_ingress = 39;
    super::save_server_settings_with_cipher(&cipher, &db, &settings)
        .await
        .unwrap();
    handle.refresh(&db).await.unwrap();
    assert_eq!(handle.current(), settings);
    let other = runinator_secrets::secret_cipher::SecretCipher::new("unrelated-key");
    assert!(
        super::load_persisted_server_settings_with_cipher(&other, &db)
            .await
            .is_err()
    );
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn shared_reader_uses_the_injected_cipher_and_hides_reserved_schema() {
    use runinator_secrets::secret_cipher::SecretCipher;
    let directory = tempfile::tempdir().unwrap();
    let db = runinator_database::sqlite::SqliteDb::new(
        directory.path().join("settings.db").to_str().unwrap(),
    )
    .await
    .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let cipher = SecretCipher::new("reader-specific-key");
    let value = runinator_models::json!(42);
    let bytes =
        validate_and_encode(SettingKind::Config, "scope", "answer", &value, None, None).unwrap();
    db.upsert_setting(
        None,
        SettingKind::Config,
        "scope".into(),
        "answer".into(),
        cipher.encrypt(&bytes),
        1,
    )
    .await
    .unwrap();
    let reader = runinator_settings::SettingsReader::new(&db, &cipher);
    assert_eq!(
        reader.config_value(None, "scope", "answer").await.unwrap(),
        Some(value.clone())
    );
    assert_eq!(
        reader.config_tree(None).await,
        runinator_models::json!({"scope": {"answer": 42}})
    );
    let other = SecretCipher::new("wrong-key");
    assert!(
        runinator_settings::SettingsReader::new(&db, &other)
            .config_value(None, "scope", "answer")
            .await
            .unwrap()
            .is_none()
    );
    let policy = runinator_models::server_settings::ServerSettings::default();
    super::save_server_settings_with_cipher(&cipher, &db, &policy)
        .await
        .unwrap();
    let types = reader.config_type_tree(None).await;
    assert_eq!(
        types,
        runinator_models::types::RuninatorType::open_structure(
            [(
                "scope",
                runinator_models::types::RuninatorType::open_structure(
                    [(
                        "answer",
                        runinator_models::types::RuninatorType::infer_from_value(&value)
                    )],
                    runinator_models::types::RuninatorType::Any
                )
            )],
            runinator_models::types::RuninatorType::Any
        )
    );
}
