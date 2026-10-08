use crate::{decode_config_value, stored_config_type};
use runinator_models::{
    settings::SettingKind,
    types::RuninatorType,
    value::{Map, Value},
};
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::EngineStore;
use std::collections::BTreeMap;
use uuid::Uuid;

/// reads decrypted settings through the supplied store and credential key.
pub struct SettingsReader<'a, T> {
    pub store: &'a T,
    pub cipher: &'a SecretCipher,
}

impl<'a, T: EngineStore> SettingsReader<'a, T> {
    pub fn new(store: &'a T, cipher: &'a SecretCipher) -> Self {
        Self { store, cipher }
    }
    pub async fn config_tree(&self, org_id: Option<Uuid>) -> Value {
        let db = self.store;
        let cipher = self.cipher;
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

    pub async fn config_tree_for_workflow(
        &self,
        workflow: &runinator_models::workflows::WorkflowDefinition,
    ) -> Value {
        let db = self.store;
        let cipher = self.cipher;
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

    pub async fn config_value(
        &self,
        org_id: Option<Uuid>,
        scope: &str,
        name: &str,
    ) -> Result<Option<Value>, runinator_platform::errors::SendableError> {
        let db = self.store;
        let cipher = self.cipher;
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

    pub async fn config_type_tree(&self, org_id: Option<Uuid>) -> RuninatorType {
        let db = self.store;
        let cipher = self.cipher;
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
