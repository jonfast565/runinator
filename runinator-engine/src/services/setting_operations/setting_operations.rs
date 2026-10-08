#[allow(unused_imports)]
use super::*;

pub struct SettingOperations<T> {
    pub(super) store: Arc<T>,
    cipher: SecretCipher,
}

impl<T> SettingOperations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self {
            store,
            cipher: SecretCipher::process_default(),
        }
    }
    pub fn with_cipher(mut self, cipher: SecretCipher) -> Self {
        self.cipher = cipher;
        self
    }
}

impl<T: SettingStore + EngineStore> SettingOperations<T> {
    /// Check that a runtime setting was frozen into the admitted workflow snapshot.
    pub async fn run_admitted_setting(
        &self,
        run_id: Uuid,
        setting_id: Uuid,
    ) -> Result<bool, SendableError> {
        Ok(self
            .store
            .fetch_workflow_run(run_id)
            .await?
            .and_then(|run| run.workflow_snapshot)
            .is_some_and(|workflow| {
                crate::repository::workflow_dependency_refs(&workflow)
                    .contains(&(runinator_models::auth::ResourceType::Setting, setting_id))
            }))
    }

    pub async fn configure(
        &self,
        configuration: SettingConfiguration,
    ) -> Result<SettingRecord, SendableError> {
        let SettingConfiguration {
            org_id,
            kind,
            scope,
            name,
            value,
            schema,
            expires_at,
        } = configuration;
        let scope = scope.trim().to_string();
        let name = name.trim().to_string();
        let cipher = &self.cipher;
        let stored = self
            .store
            .fetch_setting(org_id, kind, scope.clone(), name.clone())
            .await?;
        let stored_schema = stored
            .as_ref()
            .and_then(|record| cipher.try_decrypt(&record.value))
            .and_then(|bytes| crate::settings::decode_config_schema(&bytes));
        let bytes = crate::settings::validate_and_encode_with_expiry(
            kind,
            &scope,
            &name,
            &value,
            schema.as_ref(),
            stored_schema.as_ref(),
            expires_at,
        )
        .map_err(|message| {
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                message,
            )) as SendableError
        })?;
        self.store
            .upsert_setting(
                org_id,
                kind,
                scope.clone(),
                name.clone(),
                cipher.encrypt(&bytes),
                Utc::now().timestamp(),
            )
            .await?;
        self.store
            .fetch_setting(org_id, kind, scope, name)
            .await?
            .ok_or_else(|| {
                Box::new(std::io::Error::other("setting disappeared after save")) as SendableError
            })
    }

    pub async fn import(
        &self,
        org_id: Option<Uuid>,
        bundle: &SettingsBundle,
        overwrite: bool,
    ) -> Result<Vec<SettingBundleEntry>, crate::settings::SettingBundleImportError> {
        if bundle.version != 1 {
            return Err(crate::settings::SettingBundleImportError {
                bad_request: true,
                message: format!(
                    "unsupported settings bundle version {}; expected 1",
                    bundle.version
                ),
            });
        }
        crate::settings::import_setting_bundle_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            org_id,
            bundle,
            overwrite,
        )
        .await
    }

    pub async fn move_setting(
        &self,
        id: Uuid,
        org_id: Option<Uuid>,
        kind: SettingKind,
        scope: String,
        name: String,
    ) -> Result<Option<SettingRecord>, SendableError> {
        self.store
            .move_setting(id, org_id, kind, scope.trim().into(), name.trim().into())
            .await
    }
}

impl<T: DefinitionStore + IngressStore + SettingStore + EngineStore> SettingOperations<T> {
    pub async fn delete(
        &self,
        org_id: Option<Uuid>,
        kind: SettingKind,
        scope: String,
        name: String,
    ) -> Result<Vec<String>, SendableError> {
        let Some(target) = self
            .store
            .fetch_setting(org_id, kind, scope.clone(), name.clone())
            .await?
        else {
            return Ok(Vec::new());
        };
        let mut inbound = self
            .store
            .fetch_workflows()
            .await?
            .into_iter()
            .filter(|workflow| workflow.org_id == org_id)
            .filter(|workflow| {
                let uuid_bound = workflow
                    .definition
                    .metadata
                    .pointer("/artifact_refs/settings")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|value| {
                        serde_json::from_value::<SettingBinding>(value.clone().into())
                            .is_ok_and(|binding| binding.reference.id == target.id)
                    });
                if uuid_bound {
                    return true;
                }
                let mut paths = std::collections::BTreeSet::new();
                if let Ok(graph) = serde_json::to_value(&workflow.definition) {
                    crate::repository::collect_setting_paths(&graph, &mut paths);
                }
                paths.contains(&(kind, scope.clone(), name.clone()))
            })
            .map(|workflow| workflow.artifact_path().qualified())
            .collect::<Vec<_>>();
        let pipeline_inbound = self
            .store
            .fetch_pipelines()
            .await?
            .into_iter()
            .filter(|pipeline| pipeline.org_id == org_id)
            .filter(|pipeline| {
                ingress_policy_references_setting(
                    pipeline.metadata.get("ingress"),
                    target.id,
                    kind,
                    &scope,
                    &name,
                )
            })
            .map(|pipeline| format!("pipeline:{}", pipeline.artifact_path().qualified()));
        inbound.extend(pipeline_inbound);
        let admission_inbound = self
            .store
            .fetch_active_ingress_admissions(org_id)
            .await?
            .into_iter()
            .filter(|admission| {
                ingress_policy_references_setting(
                    Some(&admission.policy),
                    target.id,
                    kind,
                    &scope,
                    &name,
                )
            })
            .map(|admission| format!("ingress:{}/{}", admission.scope, admission.correlation_key));
        inbound.extend(admission_inbound);
        inbound.sort();
        inbound.dedup();
        if inbound.is_empty() {
            self.store.delete_setting(org_id, kind, scope, name).await?;
        }
        Ok(inbound)
    }
}

fn ingress_policy_references_setting(
    value: Option<&Value>,
    setting_id: Uuid,
    kind: SettingKind,
    scope: &str,
    name: &str,
) -> bool {
    let Some(value) = value else {
        return false;
    };
    let Ok(policy) = serde_json::from_value::<runinator_models::orchestration::IngressPolicy>(
        value.clone().into(),
    ) else {
        return false;
    };
    if policy
        .setting_bindings
        .iter()
        .any(|binding| binding.reference.id == setting_id)
    {
        return true;
    }
    kind == SettingKind::Config
        && policy
            .routes
            .iter()
            .flat_map(|route| route.predicates.iter())
            .any(|predicate| predicate.config_reference() == Some((scope, name)))
}
