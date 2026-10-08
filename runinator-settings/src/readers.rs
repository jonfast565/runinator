use crate::SettingsReader;
use runinator_models::{types::RuninatorType, value::Value};
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::EngineStore;
use uuid::Uuid;

fn settings_cipher() -> SecretCipher {
    SecretCipher::process_default()
}

pub async fn config_tree<T: EngineStore>(db: &T, org_id: Option<Uuid>) -> Value {
    config_tree_with_cipher(&settings_cipher(), db, org_id).await
}

pub async fn config_tree_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
) -> Value {
    SettingsReader::new(db, cipher).config_tree(org_id).await
}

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
    SettingsReader::new(db, cipher)
        .config_tree_for_workflow(workflow)
        .await
}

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
    SettingsReader::new(db, cipher)
        .config_value(org_id, scope, name)
        .await
}

pub async fn config_type_tree<T: EngineStore>(db: &T, org_id: Option<Uuid>) -> RuninatorType {
    config_type_tree_with_cipher(&settings_cipher(), db, org_id).await
}

pub async fn config_type_tree_with_cipher<T: EngineStore>(
    cipher: &SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
) -> RuninatorType {
    SettingsReader::new(db, cipher)
        .config_type_tree(org_id)
        .await
}
