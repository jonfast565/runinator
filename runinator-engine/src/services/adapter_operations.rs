//! Application service for orchestration-adapter persistence and normalized ingress routing.
//!
//! Provider-host HTTP remains at the transport edge. Durable adapter revisions, secret lookup,
//! correlation aliases, and workflow/pipeline admission lookup live here so every transport sees
//! one storage contract.

use std::{collections::BTreeMap, sync::Arc};

use chrono::{DateTime, Utc};
use runinator_models::{
    adapter_control::AdapterDeliveryRecord,
    errors::SendableError,
    orchestration::{
        AdapterDefinition, AdapterRevision, IngressAction, IngressAdmissionStatus,
        IngressLifecycle, IngressPolicy, IngressTargetKind, NormalizedAdapterEvent,
        OrchestrationPolicy,
    },
    settings::SettingKind,
};
use runinator_secrets::{secret_cipher::SecretCipher, stored_secret::StoredSecret};
use runinator_store::{
    RuntimeStore,
    roles::{
        DefinitionStore, IngressStore, NewAdapterDefinition, NewAdapterRevision, OrchestrationStore,
    },
};
use uuid::Uuid;

use super::choose_intent;
use crate::repository;

#[derive(Clone)]
pub struct AdapterOperations<T> {
    pub(super) store: Arc<T>,
}

impl<T> AdapterOperations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self { store }
    }
}

impl<T: OrchestrationStore> AdapterOperations<T> {
    pub async fn list(
        &self,
        org_id: Option<Uuid>,
    ) -> Result<Vec<AdapterDefinition>, SendableError> {
        self.store.fetch_orchestration_adapters(org_id).await
    }

    pub async fn fetch(&self, id: Uuid) -> Result<Option<AdapterDefinition>, SendableError> {
        self.store.fetch_orchestration_adapter(id).await
    }

    pub async fn fetch_by_endpoint(
        &self,
        endpoint: String,
    ) -> Result<Option<AdapterDefinition>, SendableError> {
        self.store
            .fetch_orchestration_adapter_by_endpoint(endpoint)
            .await
    }

    pub async fn revisions(&self, id: Uuid) -> Result<Vec<AdapterRevision>, SendableError> {
        self.store.fetch_orchestration_adapter_revisions(id).await
    }

    pub async fn current_revision(
        &self,
        adapter: &AdapterDefinition,
    ) -> Result<Option<AdapterRevision>, SendableError> {
        self.store
            .fetch_orchestration_adapter_revision(adapter.id, adapter.current_revision)
            .await
    }

    pub async fn create(
        &self,
        adapter: NewAdapterDefinition,
        now: DateTime<Utc>,
    ) -> Result<(AdapterDefinition, AdapterRevision), SendableError> {
        self.store.create_orchestration_adapter(adapter, now).await
    }

    pub async fn create_revision(
        &self,
        revision: NewAdapterRevision,
        now: DateTime<Utc>,
    ) -> Result<Option<(AdapterDefinition, AdapterRevision)>, SendableError> {
        self.store
            .create_orchestration_adapter_revision(revision, now)
            .await
    }

    pub async fn set_enabled(
        &self,
        id: Uuid,
        enabled: bool,
        now: DateTime<Utc>,
    ) -> Result<Option<AdapterDefinition>, SendableError> {
        self.store
            .set_orchestration_adapter_enabled(id, enabled, now)
            .await
    }

    pub async fn delete(&self, id: Uuid) -> Result<bool, SendableError> {
        self.store.delete_orchestration_adapter(id).await
    }

    pub async fn update_delivery(
        &self,
        delivery: AdapterDeliveryRecord,
    ) -> Result<(), SendableError> {
        self.store.update_adapter_delivery(delivery).await
    }

    pub async fn poll_status(
        &self,
        id: Uuid,
    ) -> Result<Option<runinator_models::orchestration::AdapterPollStatus>, SendableError> {
        self.store.fetch_orchestration_adapter_poll_status(id).await
    }
}

impl<T: RuntimeStore> AdapterOperations<T> {
    pub async fn resolve_secrets(
        &self,
        org_id: Option<Uuid>,
        bindings: &BTreeMap<String, Uuid>,
    ) -> Result<serde_json::Value, String> {
        let cipher = SecretCipher::from_env();
        let mut values = serde_json::Map::new();
        for (name, id) in bindings {
            // an adapter may bind its own organization's secret or a platform-scoped one. the org
            // listing excludes platform rows, so fall back to the platform scope rather than
            // reporting a platform secret as missing.
            let owned = self
                .store
                .fetch_setting_by_id(org_id, *id)
                .await
                .map_err(|error| error.to_string())?;
            let record = match owned {
                Some(record) => record,
                // a platform-owned adapter already looked at the platform scope above, so only an
                // organization-owned one has somewhere left to fall back to.
                None if org_id.is_some() => self
                    .store
                    .fetch_setting_by_id(None, *id)
                    .await
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("secret binding '{name}' does not exist"))?,
                None => return Err(format!("secret binding '{name}' does not exist")),
            };
            if record.kind != SettingKind::Secret {
                return Err(format!("binding '{name}' does not reference a Secret"));
            }
            // tenancy lives in `org_id`. `scope` is the authored namespace ("jira"), so comparing
            // it to an "org:{uuid}" key never matched and rejected every bound secret. a platform
            // secret (`org_id` is `None`) stays visible to every organization.
            if record.org_id.is_some_and(|owner| Some(owner) != org_id) {
                return Err(format!(
                    "secret binding '{name}' is outside the adapter organization"
                ));
            }
            let opened = cipher
                .try_decrypt(&record.value)
                .ok_or_else(|| format!("secret binding '{name}' could not be decrypted"))?;
            let secret = StoredSecret::decode(&opened)?;
            if secret
                .expires_at
                .is_some_and(|expires| expires <= Utc::now())
            {
                return Err(format!("secret binding '{name}' is expired"));
            }
            values.insert(name.clone(), serde_json::Value::String(secret.value));
        }
        Ok(serde_json::Value::Object(values))
    }
}

impl<T: DefinitionStore + IngressStore + RuntimeStore> AdapterOperations<T> {
    pub async fn pipeline_for_event(
        &self,
        adapter: &AdapterDefinition,
        event: &NormalizedAdapterEvent,
    ) -> Result<Uuid, AdapterRoutingError> {
        if let Some(admission) = self
            .store
            .fetch_ingress_admission(
                adapter.org_id,
                event.scope.clone(),
                event.correlation_key.clone(),
            )
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
        {
            return match admission.target.kind {
                IngressTargetKind::Pipeline => Ok(admission.target.id),
                IngressTargetKind::Workflow => {
                    Err("correlation key is owned by a workflow ingress target".into())
                }
            };
        }
        let mut candidates = Vec::new();
        for pipeline in self
            .store
            .fetch_pipelines()
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
        {
            if !pipeline.enabled || pipeline.org_id != adapter.org_id {
                continue;
            }
            let Some(raw_policy) = pipeline.metadata.get("ingress") else {
                continue;
            };
            let policy: IngressPolicy =
                serde_json::from_value(raw_policy.clone().into()).map_err(|error| {
                    AdapterRoutingError::Rejected(format!(
                        "pipeline '{}' has invalid ingress policy: {error}",
                        pipeline.name
                    ))
                })?;
            let policy = repository::resolve_ingress_policy_settings(
                self.store.as_ref(),
                pipeline.org_id,
                &policy,
            )
            .await
            .map_err(|error| AdapterRoutingError::Rejected(error.to_string()))?;
            if policy.scope == event.scope
                && policy.action_for_payload(
                    &event.event_type,
                    IngressLifecycle::Unbound,
                    &event.payload,
                ) == Some(IngressAction::Start)
                && let Some(id) = pipeline.id
            {
                candidates.push(id);
            }
        }
        match candidates.as_slice() {
            [pipeline_id] => Ok(*pipeline_id),
            [] => Err(AdapterRoutingError::Rejected(format!(
                "no pipeline admission route matched scope '{}' and event '{}'",
                event.scope, event.event_type
            ))),
            _ => Err(AdapterRoutingError::Rejected(format!(
                "multiple pipeline admission routes matched scope '{}' and event '{}'; make admission routes unambiguous",
                event.scope, event.event_type
            ))),
        }
    }
}

impl<T: IngressStore + OrchestrationStore> AdapterOperations<T> {
    pub async fn prepare_event(
        &self,
        org_id: Option<Uuid>,
        mut event: NormalizedAdapterEvent,
    ) -> Result<NormalizedAdapterEvent, AdapterRoutingError> {
        event
            .validate_identity()
            .map_err(AdapterRoutingError::Rejected)?;
        self.resolve_correlation_alias(org_id, &mut event).await?;
        if let Some(payload) = event.payload.as_object_mut() {
            if let Some(revision) = event.subject_revision.clone() {
                payload.insert("subject_revision".into(), revision.into());
            }
            if !event.provenance.is_null() {
                payload.insert("provenance".into(), event.provenance.clone());
            }
        }
        Ok(event)
    }

    /// Direct admission identity always wins. Otherwise, route an alias learned from an earlier
    /// phase result to its binding generation's canonical ingress key while retaining provenance.
    pub async fn resolve_correlation_alias(
        &self,
        org_id: Option<Uuid>,
        event: &mut NormalizedAdapterEvent,
    ) -> Result<(), AdapterRoutingError> {
        if self
            .store
            .fetch_ingress_admission(org_id, event.scope.clone(), event.correlation_key.clone())
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
            .is_some()
        {
            return Ok(());
        }
        let Some(alias) = self
            .store
            .fetch_orchestration_correlation_alias(
                org_id,
                event.source.clone(),
                event.scope.clone(),
                event.correlation_key.clone(),
            )
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
        else {
            return Ok(());
        };
        let Some(binding) = self
            .store
            .fetch_orchestration_binding(alias.binding_id)
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
        else {
            return Err("correlation alias refers to a missing binding".into());
        };
        if binding.generation != alias.generation {
            return Err("correlation alias generation no longer matches its binding".into());
        }
        let received = serde_json::json!({
            "source": event.source,
            "scope": event.scope,
            "correlation_key": event.correlation_key,
            "alias_id": alias.id,
        });
        match &mut event.provenance {
            runinator_models::value::Value::Object(values) => {
                values.insert("received_correlation".into(), received.into());
            }
            prior => {
                *prior = serde_json::json!({
                    "received_correlation": received,
                    "adapter_provenance": prior.clone(),
                })
                .into();
            }
        }
        event.scope = binding.scope;
        event.correlation_key = binding.correlation_key;
        Ok(())
    }
}

impl<T: DefinitionStore + IngressStore + OrchestrationStore + RuntimeStore> AdapterOperations<T> {
    pub async fn preview_event(
        &self,
        adapter: &AdapterDefinition,
        event: &NormalizedAdapterEvent,
    ) -> Result<serde_json::Value, AdapterRoutingError> {
        let received = event.clone();
        let event = &self.prepare_event(adapter.org_id, event.clone()).await?;
        let admission = self
            .store
            .fetch_ingress_admission(
                adapter.org_id,
                event.scope.clone(),
                event.correlation_key.clone(),
            )
            .await
            .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?;
        let lifecycle = admission
            .as_ref()
            .map(|admission| match admission.status {
                IngressAdmissionStatus::Active => IngressLifecycle::Active,
                IngressAdmissionStatus::Terminal => IngressLifecycle::Terminal,
            })
            .unwrap_or(IngressLifecycle::Unbound);
        let mut validation_errors = Vec::new();
        let mut pipelines = if let Some(admission) = &admission {
            match admission.target.kind {
                IngressTargetKind::Pipeline => self
                    .store
                    .fetch_pipeline(admission.target.id)
                    .await
                    .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
                    .into_iter()
                    .collect::<Vec<_>>(),
                IngressTargetKind::Workflow => {
                    validation_errors
                        .push("correlation key is owned by a workflow ingress target".to_string());
                    Vec::new()
                }
            }
        } else {
            self.store
                .fetch_pipelines()
                .await
                .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?
                .into_iter()
                .filter(|pipeline| pipeline.enabled && pipeline.org_id == adapter.org_id)
                .collect::<Vec<_>>()
        };
        pipelines.sort_by(|left, right| left.name.cmp(&right.name));

        let binding = if let Some(admission) = &admission {
            match admission.id {
                Some(id) => self
                    .store
                    .fetch_orchestration_binding_for_admission(id, admission.generation)
                    .await
                    .map_err(|error| AdapterRoutingError::Unavailable(error.to_string()))?,
                None => None,
            }
        } else {
            None
        };
        let mut matches = Vec::new();
        let mut start_matches = 0usize;
        for pipeline in pipelines {
            let pipeline_id = match pipeline.id {
                Some(id) => id,
                None => continue,
            };
            let ingress = if admission
                .as_ref()
                .is_some_and(|admission| admission.target.id == pipeline_id)
            {
                admission.as_ref().and_then(|admission| {
                    serde_json::from_value(admission.policy.clone().into()).ok()
                })
            } else {
                pipeline.metadata.get("ingress").and_then(|value| {
                    serde_json::from_value::<IngressPolicy>(value.clone().into()).ok()
                })
            };
            let Some(ingress) = ingress else {
                continue;
            };
            let ingress = match repository::resolve_ingress_policy_settings(
                self.store.as_ref(),
                admission
                    .as_ref()
                    .filter(|admission| admission.target.id == pipeline_id)
                    .and_then(|admission| admission.org_id)
                    .or(pipeline.org_id),
                &ingress,
            )
            .await
            {
                Ok(ingress) => ingress,
                Err(error) => {
                    validation_errors.push(error.to_string());
                    continue;
                }
            };
            if ingress.scope != event.scope {
                continue;
            }
            let routes = ingress.routes_for_payload(&event.event_type, lifecycle, &event.payload);
            if routes.is_empty() {
                continue;
            }
            if routes
                .iter()
                .any(|route| route.action == IngressAction::Start)
            {
                start_matches += 1;
            }
            let candidate_intents = routes
                .iter()
                .filter(|route| route.action == IngressAction::Dispatch)
                .filter_map(|route| route.intent.clone())
                .collect::<Vec<_>>();
            let orchestration = binding
                .as_ref()
                .filter(|binding| binding.pipeline_id == pipeline_id)
                .map(|binding| binding.policy.clone())
                .or_else(|| {
                    pipeline.metadata.get("orchestration").and_then(|value| {
                        serde_json::from_value::<OrchestrationPolicy>(value.clone().into()).ok()
                    })
                });
            let decision = orchestration
                .as_ref()
                .map(|policy| choose_intent(candidate_intents.iter().map(String::as_str), policy));
            matches.push(serde_json::json!({
                "pipeline_id": pipeline_id,
                "pipeline_name": pipeline.name,
                "lifecycle": lifecycle.as_str(),
                "routes": routes,
                "candidate_intents": candidate_intents,
                "winner": decision.as_ref().and_then(|decision| decision.winner.clone()),
                "suppressed_intents": decision.map(|decision| decision.suppressed).unwrap_or_default(),
                "managed": orchestration.is_some(),
            }));
        }
        if matches.is_empty() {
            validation_errors.push(format!(
                "no pipeline route matched scope '{}' and event '{}' for lifecycle '{}'",
                event.scope,
                event.event_type,
                lifecycle.as_str()
            ));
        } else if lifecycle == IngressLifecycle::Unbound && start_matches == 0 {
            validation_errors.push("matching routes do not admit a new pipeline generation".into());
        } else if lifecycle == IngressLifecycle::Unbound && start_matches > 1 {
            validation_errors.push(
                "multiple pipeline admission routes matched; admission would be rejected as ambiguous"
                    .into(),
            );
        }
        Ok(serde_json::json!({
            "received_identity": {"scope": received.scope, "correlation_key": received.correlation_key},
            "delivery_id": event.delivery_id,
            "scope": event.scope,
            "correlation_key": event.correlation_key,
            "event_type": event.event_type,
            "lifecycle": lifecycle.as_str(),
            "existing_admission": admission,
            "pipeline_matches": matches,
            "validation_errors": validation_errors,
        }))
    }
}

#[derive(Debug)]
pub enum AdapterRoutingError {
    Rejected(String),
    Unavailable(String),
}
impl From<&str> for AdapterRoutingError {
    fn from(value: &str) -> Self {
        Self::Rejected(value.into())
    }
}
impl std::fmt::Display for AdapterRoutingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (descriptor, detail) = match self {
            Self::Rejected(detail) => (crate::errors::ADAPTER_EVENT_REJECTED, detail),
            Self::Unavailable(detail) => (crate::errors::ADAPTER_EVENT_UNAVAILABLE, detail),
        };
        write!(f, "{} - {}: {detail}", descriptor.code, descriptor.summary)
    }
}
impl std::error::Error for AdapterRoutingError {}

impl<T: OrchestrationStore> AdapterOperations<T> {
    pub async fn deliveries(
        &self,
        id: Uuid,
    ) -> Result<Vec<runinator_models::adapter_control::AdapterDeliveryRecord>, SendableError> {
        self.store.fetch_adapter_deliveries(id, 250).await
    }
    pub async fn delivery(
        &self,
        id: Uuid,
    ) -> Result<Option<runinator_models::adapter_control::AdapterDeliveryRecord>, SendableError>
    {
        self.store.fetch_adapter_delivery(id).await
    }
    pub async fn decide_delivery(&self, id: Uuid, approve: bool) -> Result<bool, SendableError> {
        self.store.decide_adapter_delivery(id, approve).await
    }
    pub async fn release_paused_deliveries(&self, id: Uuid) -> Result<(u64, u64), SendableError> {
        self.store
            .release_paused_adapter_deliveries(id, 1_000)
            .await
    }
    pub async fn inspection(
        &self,
        id: Uuid,
    ) -> Result<runinator_models::adapter_control::AdapterInspection, SendableError> {
        self.store.adapter_inspection(id).await
    }
    pub async fn set_inspection(
        &self,
        value: runinator_models::adapter_control::AdapterInspection,
    ) -> Result<(), SendableError> {
        self.store.set_adapter_inspection(value).await
    }
    pub async fn attempts(
        &self,
        id: Uuid,
    ) -> Result<Vec<runinator_models::adapter_control::AdapterPollAttempt>, SendableError> {
        self.store.fetch_adapter_poll_attempts(id, 100).await
    }
}
