use super::*;
use runinator_models::{json, settings::SettingKind, value::Value};

#[test]
fn secrets_use_versioned_envelopes_and_retain_expiry() {
    let expires_at = chrono::DateTime::from_timestamp(2_000_000_000, 0).unwrap();
    let bytes = validate_and_encode_with_expiry(
        SettingKind::Secret,
        "scope",
        "name",
        &Value::String("token".into()),
        None,
        None,
        Some(expires_at),
    )
    .unwrap();
    let secret = decode_secret(&bytes).unwrap();
    assert_eq!(secret.value, "token");
    assert_eq!(secret.expires_at, Some(expires_at));
    assert!(decode_secret(b"token").is_err());
}

#[test]
fn config_preserves_schema_validation_and_legacy_decoding() {
    let value = json!({"count": 3});
    let bytes =
        validate_and_encode(SettingKind::Config, "scope", "name", &value, None, None).unwrap();
    assert_eq!(decode_config_value(&bytes), value);
    let schema = decode_config_schema(&bytes).unwrap();
    assert!(
        validate_and_encode(
            SettingKind::Config,
            "scope",
            "name",
            &json!({"count": "bad"}),
            None,
            Some(&schema)
        )
        .is_err()
    );
    assert_eq!(decode_config_value(b"42"), json!(42));
    assert_eq!(decode_config_value(b"old text"), json!("old text"));
    assert!(
        validate_and_encode_with_expiry(
            SettingKind::Config,
            "scope",
            "name",
            &value,
            None,
            None,
            Some(chrono::Utc::now())
        )
        .is_err()
    );
}
