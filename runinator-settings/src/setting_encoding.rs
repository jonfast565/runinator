use crate::{codec::value_type, stored_config::StoredConfig};
use chrono::{DateTime, Utc};
use runinator_models::{settings::SettingKind, types::RuninatorType, value::Value};
use runinator_secrets::stored_secret::StoredSecret;

/// inputs for validating and encoding a persisted setting.
pub struct SettingEncoding<'a> {
    pub kind: SettingKind,
    pub scope: &'a str,
    pub name: &'a str,
    pub value: &'a Value,
    pub schema: Option<&'a Value>,
    pub stored_schema: Option<&'a Value>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl SettingEncoding<'_> {
    pub fn encode(self) -> Result<Vec<u8>, String> {
        let Self {
            kind,
            scope,
            name,
            value,
            schema,
            stored_schema,
            expires_at,
        } = self;

        if kind == SettingKind::Config && expires_at.is_some() {
            return Err(format!(
                "config '{scope}/{name}' cannot carry secret expiry metadata"
            ));
        }
        match kind {
            SettingKind::Secret => {
                let Value::String(text) = value else {
                    return Err(format!(
                        "secret '{scope}/{name}' value must be a string, got {}",
                        value_type(value)
                    ));
                };
                if text.trim().is_empty() {
                    return Err(format!("secret '{scope}/{name}' value must not be empty"));
                }
                StoredSecret::new(text.clone(), expires_at)
                    .encode()
                    .map_err(|err| format!("failed to encode secret '{scope}/{name}': {err}"))
            }
            SettingKind::Config => {
                // a caller-supplied schema is checked as untrusted input; a stored schema (pinned on
                // the first write) is trusted; with neither, infer the schema from the value itself.
                let ty = match schema {
                    Some(schema) => {
                        RuninatorType::from_json_schema_checked(schema).map_err(|err| {
                            format!("invalid config schema for '{scope}/{name}': {err}")
                        })?
                    }
                    None => match stored_schema {
                        Some(stored) => RuninatorType::from_json_schema(stored),
                        None => RuninatorType::infer_from_value(value),
                    },
                };
                ty.validate_value(value).map_err(|violation| {
                    format!("config '{scope}/{name}' value does not match schema: {violation}")
                })?;
                serde_json::to_vec(&StoredConfig {
                    value: value.clone(),
                    schema: ty.to_json_schema(),
                })
                .map_err(|err| format!("failed to encode config '{scope}/{name}': {err}"))
            }
        }
    }
}
