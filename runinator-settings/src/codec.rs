use crate::stored_config::StoredConfig;
use chrono::{DateTime, Utc};
use runinator_models::{settings::SettingKind, types::RuninatorType, value::Value};
use runinator_secrets::stored_secret::StoredSecret;

pub fn decode_config_value(bytes: &[u8]) -> Value {
    if let Ok(stored) = serde_json::from_slice::<StoredConfig>(bytes) {
        return stored.value;
    }
    serde_json::from_slice::<Value>(bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(bytes).into_owned()))
}

pub fn decode_config_schema(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<StoredConfig>(bytes)
        .ok()
        .map(|stored| stored.schema)
}

pub fn stored_config_type(bytes: &[u8]) -> Option<RuninatorType> {
    match decode_config_schema(bytes) {
        Some(schema) => Some(RuninatorType::from_json_schema(&schema)),
        None => Some(RuninatorType::infer_from_value(&decode_config_value(bytes))),
    }
}

pub fn validate_and_encode(
    kind: SettingKind,
    scope: &str,
    name: &str,
    value: &Value,
    schema: Option<&Value>,
    stored_schema: Option<&Value>,
) -> Result<Vec<u8>, String> {
    validate_and_encode_with_expiry(kind, scope, name, value, schema, stored_schema, None)
}

pub fn validate_and_encode_with_expiry(
    kind: SettingKind,
    scope: &str,
    name: &str,
    value: &Value,
    schema: Option<&Value>,
    stored_schema: Option<&Value>,
    expires_at: Option<DateTime<Utc>>,
) -> Result<Vec<u8>, String> {
    crate::SettingEncoding {
        kind,
        scope,
        name,
        value,
        schema,
        stored_schema,
        expires_at,
    }
    .encode()
}

pub fn decode_secret(bytes: &[u8]) -> Result<StoredSecret, String> {
    StoredSecret::decode(bytes)
}

pub(crate) fn value_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
