use runinator_models::settings::SettingKind;
use runinator_models::types::RuninatorType;
use runinator_models::value::{Map, Value};
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::EngineStore;
use std::collections::BTreeMap;
use uuid::Uuid;

use serde::{Deserialize, Serialize};

// the persisted form of a config entry: the json value plus the schema it was validated against.
#[derive(Debug, Serialize, Deserialize)]
struct StoredConfig {
    value: Value,
    schema: Value,
}

fn settings_cipher() -> SecretCipher {
    SecretCipher::process_default()
}

/// the config reference tree `{ <scope>: { <name>: <value> } }`.
pub async fn config_tree<T: EngineStore>(db: &T, org_id: Option<Uuid>) -> Value {
    config_tree_with_cipher(&settings_cipher(), db, org_id).await
}

pub async fn config_tree_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
) -> Value {
    let Ok(entries) = db.list_settings(org_id).await else {
        return Value::Object(Map::new());
    };
    let mut root = Map::new();
    for entry in entries {
        if entry.kind != SettingKind::Config {
            continue;
        }
        let Some(plaintext) = cipher.try_decrypt(&entry.value) else {
            continue;
        };
        let value = decode_config_value(&plaintext);
        insert_config_value(&mut root, entry.scope, entry.name, value);
    }
    Value::Object(root)
}

/// Build the run's config snapshot and re-expose UUID-bound settings at the path the workflow was
/// authored against. A later setting move therefore changes only its current alias, not deployed
/// workflow behavior.
pub async fn config_tree_for_workflow<T: EngineStore>(
    db: &T,
    workflow: &runinator_models::workflows::WorkflowDefinition,
) -> Value {
    config_tree_for_workflow_with_cipher(&settings_cipher(), db, workflow).await
}

pub async fn config_tree_for_workflow_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    workflow: &runinator_models::workflows::WorkflowDefinition,
) -> Value {
    // Only UUID-bound config is admitted into the run snapshot. Loading the whole organization
    // tree here would bypass ownership by making unrelated settings addressable at runtime.
    let mut tree = Map::new();
    let Some(bindings) = workflow
        .definition
        .metadata
        .pointer("/artifact_refs/settings")
        .and_then(Value::as_array)
    else {
        return Value::Object(tree);
    };

    for value in bindings {
        let Ok(binding) = serde_json::from_value::<runinator_models::settings::SettingBinding>(
            value.clone().into(),
        ) else {
            continue;
        };
        if binding.kind != SettingKind::Config {
            continue;
        }
        let Some(path) = binding.reference.authored_path else {
            continue;
        };
        let Some(scope_name) = path.namespace else {
            continue;
        };
        let Ok(Some(record)) = db
            .fetch_setting_by_id(workflow.org_id, binding.reference.id)
            .await
        else {
            continue;
        };
        if record.org_id != workflow.org_id {
            continue;
        }
        let Some(plaintext) = cipher.try_decrypt(&record.value) else {
            continue;
        };
        insert_config_value(
            &mut tree,
            scope_name,
            path.key,
            decode_config_value(&plaintext),
        );
    }
    Value::Object(tree)
}

fn insert_config_value(root: &mut Map, scope: String, name: String, value: Value) {
    let scope = root
        .entry(scope)
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(scope) = scope.as_object_mut() else {
        return;
    };
    scope.insert(name, value);
}

/// fetch one config value by scope/name, decrypting and decoding the persisted payload.
pub async fn config_value<T: EngineStore>(
    db: &T,
    org_id: Option<Uuid>,
    scope: &str,
    name: &str,
) -> Result<Option<Value>, runinator_platform::errors::SendableError> {
    config_value_with_cipher(&settings_cipher(), db, org_id, scope, name).await
}

pub async fn config_value_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
    scope: &str,
    name: &str,
) -> Result<Option<Value>, runinator_platform::errors::SendableError> {
    let Some(record) = db
        .fetch_setting(
            org_id,
            SettingKind::Config,
            scope.to_string(),
            name.to_string(),
        )
        .await?
    else {
        return Ok(None);
    };

    let Some(plaintext) = cipher.try_decrypt(&record.value) else {
        return Ok(None);
    };
    Ok(Some(decode_config_value(&plaintext)))
}

/// the config type tree `{ <scope>: { <name>: <type> } }` used to type-check config refs.
pub async fn config_type_tree<T: EngineStore>(db: &T, org_id: Option<Uuid>) -> RuninatorType {
    config_type_tree_with_cipher(&settings_cipher(), db, org_id).await
}

pub async fn config_type_tree_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
) -> RuninatorType {
    let Ok(entries) = db.list_settings(org_id).await else {
        return RuninatorType::map(RuninatorType::Any);
    };
    let mut scopes: BTreeMap<String, BTreeMap<String, RuninatorType>> = BTreeMap::new();
    for entry in entries {
        if entry.kind != SettingKind::Config {
            continue;
        }
        let Some(plaintext) = cipher.try_decrypt(&entry.value) else {
            continue;
        };
        let Some(ty) = stored_config_type(&plaintext) else {
            continue;
        };
        scopes
            .entry(entry.scope)
            .or_default()
            .insert(entry.name, ty);
    }
    let scope_fields = scopes.into_iter().map(|(scope, names)| {
        (
            scope,
            RuninatorType::open_structure(names, RuninatorType::Any),
        )
    });
    RuninatorType::open_structure(scope_fields, RuninatorType::Any)
}

/// decode a stored config payload back to its json value.
pub fn decode_config_value(bytes: &[u8]) -> Value {
    if let Ok(stored) = serde_json::from_slice::<StoredConfig>(bytes) {
        return stored.value;
    }
    serde_json::from_slice::<Value>(bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(bytes).into_owned()))
}

/// the schema pinned in a stored config payload, if it carries one.
pub fn decode_config_schema(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<StoredConfig>(bytes)
        .ok()
        .map(|stored| stored.schema)
}

/// the pinned type of a stored config slot, decoded from its bytes.
pub fn stored_config_type(bytes: &[u8]) -> Option<RuninatorType> {
    match decode_config_schema(bytes) {
        Some(schema) => Some(RuninatorType::from_json_schema(&schema)),
        None => Some(RuninatorType::infer_from_value(&decode_config_value(bytes))),
    }
}

/// validate a value for its kind and produce the bytes to persist.
pub fn validate_and_encode(
    kind: SettingKind,
    scope: &str,
    name: &str,
    value: &Value,
    schema: Option<&Value>,
    stored_schema: Option<&Value>,
) -> Result<Vec<u8>, String> {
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
            Ok(text.clone().into_bytes())
        }
        SettingKind::Config => {
            let ty = match schema {
                Some(schema) => RuninatorType::from_json_schema_checked(schema)
                    .map_err(|err| format!("invalid config schema for '{scope}/{name}': {err}"))?,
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

fn value_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
