// typed encoding and validation for the unified settings store. config values carry a json-schema
// (declared on the request, else inferred from the value on first write) that is pinned per
// (scope, name) and validated on every later write (hard error on mismatch); secrets are
// implicitly string-typed. the encode/decode helpers are pure: callers pass the previously-stored
// schema (decoded from the persisted bytes) so they never touch the database. `config_type_tree`
// is the one database-reading helper, used by workflow validation to type-check `config.*` refs.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use chrono::{DateTime, Utc};
use runinator_models::artifacts::ArtifactPath;
use runinator_models::billing::AI_RATE_CARD_NAME;
use runinator_models::billing::AI_RATE_CARD_SCOPE;
use runinator_models::billing::RateCard;
use runinator_models::bundles::SettingBundleEntry;
use runinator_models::bundles::SettingsBundle;
use runinator_models::licensing::LICENSE_INSTALLATION_ID_NAME;
use runinator_models::licensing::LICENSE_SETTINGS_SCOPE;
use runinator_models::licensing::LICENSE_TOKEN_NAME;
use runinator_models::operating_profile::OPERATING_PROFILE_NAME;
use runinator_models::operating_profile::OPERATING_PROFILE_SCOPE;
use runinator_models::operating_profile::OPERATING_PROFILE_TRANSITION_NAME;
use runinator_models::operating_profile::OperatingProfile;
use runinator_models::operating_profile::OperatingProfileState;
use runinator_models::operating_profile::ProfileTransition;
use runinator_models::server_settings::SERVER_SETTINGS_NAME;
use runinator_models::server_settings::SERVER_SETTINGS_SCOPE;
use runinator_models::server_settings::ServerSettings;
use runinator_models::settings::SettingBinding;
use runinator_models::settings::SettingKind;
use runinator_models::types::RuninatorType;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_secrets::stored_secret::StoredSecret;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, SettingStore},
};

use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use uuid::Uuid;

pub use runinator_runtime::config::{
    decode_config_schema, decode_config_value, stored_config_type,
};

/// validate a value for its kind and produce the bytes to persist. config validates against a
/// schema (the request's, else `stored_schema` pinned on the first write, else one inferred from
/// the value on first write) and must conform to it; secrets must be a non-empty string.
/// `stored_schema` is the schema decoded from this slot's previously-stored bytes, if any.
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

/// validate and encode a setting, attaching optional expiry metadata to secrets.
pub fn validate_and_encode_with_expiry(
    kind: SettingKind,
    scope: &str,
    name: &str,
    value: &Value,
    schema: Option<&Value>,
    stored_schema: Option<&Value>,
    expires_at: Option<DateTime<Utc>>,
) -> Result<Vec<u8>, String> {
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

/// Decode a stored versioned secret envelope and its optional expiry metadata.
pub fn decode_secret(bytes: &[u8]) -> Result<StoredSecret, String> {
    StoredSecret::decode(bytes)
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

// the cipher that protects setting values at rest, keyed by `RUNINATOR_CREDENTIAL_KEY` (plus any
// rotation-overlap keys in `RUNINATOR_CREDENTIAL_KEY_PREVIOUS`). the value column holds ciphertext;
// only the web service and engine hold the keys.
fn settings_cipher() -> SecretCipher {
    SecretCipher::process_default()
}

/// Import settings through the supplied store, preserving the reconciliation semantics used by
/// both the credentials endpoint and compiled packs. Passing a transactional store makes these
/// writes part of the caller's larger operation.
pub async fn import_setting_bundle_with<T: SettingStore + EngineStore>(
    db: &T,
    org_id: Option<Uuid>,
    bundle: &SettingsBundle,
    overwrite: bool,
) -> Result<Vec<SettingBundleEntry>, SettingBundleImportError> {
    import_setting_bundle_with_cipher(&settings_cipher(), db, org_id, bundle, overwrite).await
}

pub async fn import_setting_bundle_with_cipher<T: SettingStore + EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
    bundle: &SettingsBundle,
    overwrite: bool,
) -> Result<Vec<SettingBundleEntry>, SettingBundleImportError> {
    let mut imported = Vec::with_capacity(bundle.settings.len());
    for setting in &bundle.settings {
        if runinator_models::server_settings::is_reserved_server_setting(
            setting.kind,
            &setting.scope,
            &setting.name,
        ) {
            return Err(SettingBundleImportError {
                bad_request: true,
                message: "server/operational_policy is reserved for the server settings API".into(),
            });
        }
        let incoming_ts = setting.updated_at.map(|updated_at| updated_at.timestamp());
        let stored = db
            .fetch_setting(
                org_id,
                setting.kind,
                setting.scope.clone(),
                setting.name.clone(),
            )
            .await
            .map_err(|error| SettingBundleImportError {
                bad_request: false,
                message: error.to_string(),
            })?;
        if let Some(stored) = &stored {
            let is_newer = incoming_ts
                .map(|timestamp| timestamp > stored.updated_at)
                .unwrap_or(false);
            if !overwrite && !is_newer {
                log::info!(
                    "Skipping import of {} {}/{}: stored copy is up to date",
                    setting.kind.as_str(),
                    setting.scope,
                    setting.name
                );
                imported.push(redacted_entry(setting));
                continue;
            }
        }
        let stored_schema = stored
            .as_ref()
            .and_then(|record| cipher.try_decrypt(&record.value))
            .and_then(|bytes| decode_config_schema(&bytes));
        let bytes = validate_and_encode_with_expiry(
            setting.kind,
            &setting.scope,
            &setting.name,
            &setting.value,
            setting.schema.as_ref(),
            stored_schema.as_ref(),
            setting.expires_at,
        )
        .map_err(|message| SettingBundleImportError {
            bad_request: true,
            message,
        })?;
        db.upsert_setting(
            org_id,
            setting.kind,
            setting.scope.clone(),
            setting.name.clone(),
            cipher.encrypt(&bytes),
            incoming_ts.unwrap_or_else(|| Utc::now().timestamp()),
        )
        .await
        .map_err(|error| SettingBundleImportError {
            bad_request: false,
            message: error.to_string(),
        })?;
        imported.push(redacted_entry(setting));
    }
    Ok(imported)
}

fn redacted_entry(setting: &SettingBundleEntry) -> SettingBundleEntry {
    SettingBundleEntry {
        scope: setting.scope.clone(),
        name: setting.name.clone(),
        value: Value::Null,
        schema: None,
        kind: setting.kind,
        updated_at: setting.updated_at,
        expires_at: setting.expires_at,
    }
}

/// the config type tree `{ <scope>: { <name>: <type> } }` used to type-check `config.*` references
/// at workflow validation. each level is an open struct, so a not-yet-configured scope or name
/// stays permissive (`any`) rather than failing validation.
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
        if runinator_models::server_settings::is_reserved_server_setting(
            entry.kind,
            &entry.scope,
            &entry.name,
        ) {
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

/// Resolve one UUID-bound config setting for an ingress policy. The binding UUID is authoritative;
/// the authored path is retained solely for source round-tripping and matching the policy reference.
pub(crate) async fn config_value_for_binding<T: EngineStore>(
    db: &T,
    org_id: Option<Uuid>,
    binding: &SettingBinding,
) -> Result<Value, SendableError> {
    config_value_for_binding_with_cipher(&settings_cipher(), db, org_id, binding).await
}

pub(crate) async fn config_value_for_binding_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
    binding: &SettingBinding,
) -> Result<Value, SendableError> {
    let path = binding
        .reference
        .authored_path
        .as_ref()
        .cloned()
        .unwrap_or_else(|| ArtifactPath::new(None, "<unknown>"));
    if binding.kind != SettingKind::Config {
        return Err(crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
            "ingress setting '{}' is not a config setting",
            path.qualified()
        )));
    }
    let record = db
        .fetch_setting_by_id(org_id, binding.reference.id)
        .await?
        .filter(|record| record.org_id == org_id && record.kind == SettingKind::Config)
        .ok_or_else(|| {
            crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
                "ingress config setting '{}' is missing or inaccessible",
                path.qualified()
            ))
        })?;
    let plaintext = cipher.try_decrypt(&record.value).ok_or_else(|| {
        crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
            "ingress config setting '{}' could not be decrypted",
            path.qualified()
        ))
    })?;
    Ok(decode_config_value(&plaintext))
}

/// Report organization workflows whose durable setting UUID still points at a platform-owned row.
/// The migration deliberately does not copy or fall back to those values.
pub async fn audit_platform_setting_bindings<T: EngineStore + DefinitionStore>(db: &T) {
    let Ok(settings) = db.list_all_settings().await else {
        return;
    };
    let platform_ids = settings
        .into_iter()
        .filter(|setting| setting.org_id.is_none())
        .map(|setting| setting.id)
        .collect::<std::collections::HashSet<_>>();
    let Ok(workflows) = db.fetch_workflows().await else {
        return;
    };
    for workflow in workflows
        .into_iter()
        .filter(|workflow| workflow.org_id.is_some())
    {
        let references_platform = workflow
            .definition
            .metadata
            .pointer("/artifact_refs/settings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|value| {
                serde_json::from_value::<runinator_models::settings::SettingBinding>(
                    value.clone().into(),
                )
                .ok()
            })
            .any(|binding| platform_ids.contains(&binding.reference.id));
        if references_platform {
            log::warn!(
                "migration audit: organization workflow '{}' references a platform-owned setting; recreate the setting explicitly in organization {:?}",
                workflow.artifact_path().qualified(),
                workflow.org_id
            );
        }
    }
}

/// Load the platform operating policy, falling back field-by-field to the compiled defaults when
/// no row exists or an older stored document predates newly-added fields.
pub async fn load_server_settings<T: EngineStore>(db: &T) -> Result<ServerSettings, SendableError> {
    load_server_settings_with_cipher(&settings_cipher(), db).await
}

pub async fn load_server_settings_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<ServerSettings, SendableError> {
    let records = db.list_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == SERVER_SETTINGS_SCOPE
            && record.name == SERVER_SETTINGS_NAME
    }) else {
        // Compatibility for deployments that saved the original one-field auth policy before the
        // unified server policy existed. The next UI save writes the consolidated document.
        let mut settings = ServerSettings::default();
        if let Some(record) = records.iter().find(|record| {
            record.kind == SettingKind::Config
                && record.scope == "auth"
                && record.name == "max_refreshes"
        }) && let Some(bytes) = cipher.try_decrypt(&record.value)
            && let Ok(value) = serde_json::from_slice::<u64>(&bytes)
        {
            settings.authentication.max_refreshes = value;
        }
        settings.validate().map_err(|message| {
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                message,
            )) as SendableError
        })?;
        return Ok(settings);
    };
    decode_server_settings_with_cipher(cipher, &record.value)
}

/// Load the unified policy only when it has been explicitly persisted. Bootstrap-only services
/// use this to preserve their command-line defaults until an administrator first saves policy.
pub async fn load_persisted_server_settings<T: SettingStore>(
    db: &T,
) -> Result<Option<ServerSettings>, SendableError> {
    load_persisted_server_settings_with_cipher(&settings_cipher(), db).await
}

pub async fn load_persisted_server_settings_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<Option<ServerSettings>, SendableError> {
    let records = db.list_stored_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == SERVER_SETTINGS_SCOPE
            && record.name == SERVER_SETTINGS_NAME
    }) else {
        return Ok(None);
    };
    decode_server_settings_with_cipher(cipher, &record.value).map(Some)
}

#[cfg(test)]
fn decode_server_settings(bytes: &[u8]) -> Result<ServerSettings, SendableError> {
    decode_server_settings_with_cipher(&settings_cipher(), bytes)
}

fn decode_server_settings_with_cipher(
    cipher: &SecretCipher,
    bytes: &[u8],
) -> Result<ServerSettings, SendableError> {
    let plaintext = cipher.try_decrypt(bytes).ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "server settings could not be decrypted with the configured credential key",
        )) as SendableError
    })?;
    let decoded = decode_config_value(&plaintext);
    let settings: ServerSettings = serde_json::from_value(decoded.into()).map_err(|error| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("stored server settings are invalid: {error}"),
        )) as SendableError
    })?;
    settings.validate().map_err(|message| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message,
        )) as SendableError
    })?;
    Ok(settings)
}

/// Validate and persist the complete platform operating policy as one atomic config value.
pub async fn save_server_settings<T: SettingStore>(
    db: &T,
    settings: &ServerSettings,
) -> Result<(), SendableError> {
    save_server_settings_with_cipher(&settings_cipher(), db, settings).await
}

pub async fn save_server_settings_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    settings: &ServerSettings,
) -> Result<(), SendableError> {
    settings.validate().map_err(|message| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            message,
        )) as SendableError
    })?;
    let value = Value::from(
        serde_json::to_value(settings).map_err(|error| Box::new(error) as SendableError)?,
    );
    save_config_value_with_cipher(
        cipher,
        db,
        SERVER_SETTINGS_SCOPE,
        SERVER_SETTINGS_NAME,
        &value,
    )
    .await
}

/// Load the database's operating-profile safety marker.
pub async fn load_operating_profile_state<T: SettingStore>(
    db: &T,
) -> Result<Option<OperatingProfileState>, SendableError> {
    load_operating_profile_state_with_cipher(&settings_cipher(), db).await
}

pub async fn load_operating_profile_state_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<Option<OperatingProfileState>, SendableError> {
    let records = db.list_stored_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == OPERATING_PROFILE_SCOPE
            && record.name == OPERATING_PROFILE_NAME
    }) else {
        return Ok(None);
    };
    let plaintext = cipher.try_decrypt(&record.value).ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "operating profile marker could not be decrypted",
        )) as SendableError
    })?;
    let decoded = decode_config_value(&plaintext);
    serde_json::from_value(decoded.into())
        .map(Some)
        .map_err(|error| Box::new(error) as SendableError)
}

/// Persist the selected profile while retaining whether the database ever crossed a trust boundary.
pub async fn save_operating_profile_state<T: SettingStore>(
    db: &T,
    profile: OperatingProfile,
    previously_collaborative: bool,
) -> Result<OperatingProfileState, SendableError> {
    save_operating_profile_state_with_cipher(
        &settings_cipher(),
        db,
        profile,
        previously_collaborative,
    )
    .await
}

pub async fn save_operating_profile_state_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    profile: OperatingProfile,
    previously_collaborative: bool,
) -> Result<OperatingProfileState, SendableError> {
    let state = OperatingProfileState {
        current: profile,
        ever_collaborative: previously_collaborative || profile.authentication_required(),
    };
    let value =
        Value::from(serde_json::to_value(state).map_err(|error| Box::new(error) as SendableError)?);
    save_config_value_with_cipher(
        cipher,
        db,
        OPERATING_PROFILE_SCOPE,
        OPERATING_PROFILE_NAME,
        &value,
    )
    .await?;
    Ok(state)
}

/// Load the last durable profile transition, including terminal outcomes.
pub async fn load_profile_transition<T: SettingStore>(
    db: &T,
) -> Result<Option<ProfileTransition>, SendableError> {
    load_profile_transition_with_cipher(&settings_cipher(), db).await
}

pub async fn load_profile_transition_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<Option<ProfileTransition>, SendableError> {
    let records = db.list_stored_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == OPERATING_PROFILE_SCOPE
            && record.name == OPERATING_PROFILE_TRANSITION_NAME
    }) else {
        return Ok(None);
    };
    let plaintext = cipher.try_decrypt(&record.value).ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "profile transition could not be decrypted",
        )) as SendableError
    })?;
    serde_json::from_value(decode_config_value(&plaintext).into())
        .map(Some)
        .map_err(|error| Box::new(error) as SendableError)
}

/// Persist transition progress so a restart can safely recover the profile boundary.
pub async fn save_profile_transition<T: SettingStore>(
    db: &T,
    transition: &ProfileTransition,
) -> Result<(), SendableError> {
    save_profile_transition_with_cipher(&settings_cipher(), db, transition).await
}

pub async fn save_profile_transition_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    transition: &ProfileTransition,
) -> Result<(), SendableError> {
    let value = Value::from(
        serde_json::to_value(transition).map_err(|error| Box::new(error) as SendableError)?,
    );
    save_config_value_with_cipher(
        cipher,
        db,
        OPERATING_PROFILE_SCOPE,
        OPERATING_PROFILE_TRANSITION_NAME,
        &value,
    )
    .await
}

/// Load or create the stable installation identity used to bind commercial licenses.
pub async fn load_or_create_license_installation_id<T: SettingStore>(
    db: &T,
) -> Result<Uuid, SendableError> {
    load_or_create_license_installation_id_with_cipher(&settings_cipher(), db).await
}

pub async fn load_or_create_license_installation_id_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<Uuid, SendableError> {
    if let Some(value) =
        load_server_string_setting_with_cipher(cipher, db, LICENSE_INSTALLATION_ID_NAME).await?
    {
        return Uuid::parse_str(&value).map_err(|error| Box::new(error) as SendableError);
    }
    let installation_id = Uuid::new_v4();
    save_server_string_setting_with_cipher(
        cipher,
        db,
        LICENSE_INSTALLATION_ID_NAME,
        &installation_id.to_string(),
    )
    .await?;
    Ok(installation_id)
}

/// Load the installed signed license token, if one exists.
pub async fn load_license_token<T: SettingStore>(db: &T) -> Result<Option<String>, SendableError> {
    load_license_token_with_cipher(&settings_cipher(), db).await
}

pub async fn load_license_token_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<Option<String>, SendableError> {
    load_server_string_setting_with_cipher(cipher, db, LICENSE_TOKEN_NAME).await
}

/// Persist the exact signed token after successful verification.
pub async fn save_license_token<T: SettingStore>(db: &T, token: &str) -> Result<(), SendableError> {
    save_license_token_with_cipher(&settings_cipher(), db, token).await
}

pub async fn save_license_token_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    token: &str,
) -> Result<(), SendableError> {
    save_server_string_setting_with_cipher(cipher, db, LICENSE_TOKEN_NAME, token).await
}

async fn load_server_string_setting_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    name: &str,
) -> Result<Option<String>, SendableError> {
    let records = db.list_stored_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == LICENSE_SETTINGS_SCOPE
            && record.name == name
    }) else {
        return Ok(None);
    };
    let plaintext = cipher.try_decrypt(&record.value).ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{name} could not be decrypted"),
        )) as SendableError
    })?;
    let decoded = decode_config_value(&plaintext);
    match decoded {
        Value::String(value) => Ok(Some(value)),
        _ => Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{name} is not a string"),
        ))),
    }
}

async fn save_server_string_setting_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    name: &str,
    value: &str,
) -> Result<(), SendableError> {
    let value = Value::String(value.to_string());
    save_config_value_with_cipher(cipher, db, LICENSE_SETTINGS_SCOPE, name, &value).await
}

async fn save_config_value_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    scope: &str,
    name: &str,
    value: &Value,
) -> Result<(), SendableError> {
    let bytes = validate_and_encode(SettingKind::Config, scope, name, value, None, None).map_err(
        |message| {
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                message,
            )) as SendableError
        },
    )?;
    db.upsert_setting(
        None,
        SettingKind::Config,
        scope.into(),
        name.into(),
        cipher.encrypt(&bytes),
        Utc::now().timestamp(),
    )
    .await
}

/// Load the platform AI rate card. Infrastructure rates retain their compiled defaults and AI
/// entries default empty so an unknown model is never silently priced as free.
pub async fn load_rate_card<T: EngineStore>(db: &T) -> Result<RateCard, SendableError> {
    load_rate_card_with_cipher(&settings_cipher(), db).await
}

pub async fn load_rate_card_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
) -> Result<RateCard, SendableError> {
    let records = db.list_settings(None).await?;
    let Some(record) = records.iter().find(|record| {
        record.kind == SettingKind::Config
            && record.scope == AI_RATE_CARD_SCOPE
            && record.name == AI_RATE_CARD_NAME
    }) else {
        return Ok(RateCard::default_card());
    };
    let plaintext = cipher.try_decrypt(&record.value).ok_or_else(|| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "AI rate card could not be decrypted with the configured credential key",
        )) as SendableError
    })?;
    let decoded = decode_config_value(&plaintext);
    serde_json::from_value(decoded.into()).map_err(|error| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("stored AI rate card is invalid: {error}"),
        )) as SendableError
    })
}

pub async fn save_rate_card<T: SettingStore>(db: &T, card: &RateCard) -> Result<(), SendableError> {
    save_rate_card_with_cipher(&settings_cipher(), db, card).await
}

pub async fn save_rate_card_with_cipher<T: SettingStore>(
    cipher: &SecretCipher,
    db: &T,
    card: &RateCard,
) -> Result<(), SendableError> {
    let value = Value::from(serde_json::to_value(card)?);
    save_config_value_with_cipher(cipher, db, AI_RATE_CARD_SCOPE, AI_RATE_CARD_NAME, &value).await
}

/// Refresh the shared snapshot so UI changes take effect without restarting server or worker
/// replicas. The refresh interval itself is read from the current snapshot.
pub async fn run_server_settings_refresher<T: EngineStore + SettingStore>(
    db: Arc<T>,
    settings: ServerSettingsHandle,
    shutdown: Arc<Notify>,
) {
    loop {
        let delay = Duration::from_secs(
            settings
                .current()
                .orchestration
                .settings_refresh_interval_seconds,
        );
        tokio::select! {
            _ = shutdown.notified() => return,
            _ = tokio::time::sleep(delay) => {
                if let Err(error) = settings.refresh(db.as_ref()).await {
                    log::warn!("failed to refresh server settings: {error}");
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;

mod stored_config;
use stored_config::StoredConfig;

mod setting_bundle_import_error;
pub use setting_bundle_import_error::SettingBundleImportError;

mod server_settings_handle;
pub use server_settings_handle::ServerSettingsHandle;
