//! Provider-neutral ingress admission before a workflow or pipeline run is created.

use std::sync::Arc;

use chrono::Utc;
use runinator_models::ingress_control::ExternalIngressCapture;
use runinator_models::ingress_control::ExternalIngressGate;
use runinator_models::ingress_control::ExternalIngressGateMode;
use runinator_models::ingress_control::ExternalIngressRecord;
use runinator_models::ingress_control::INGRESS_CONTROL_QUEUE_CAPACITY;
use runinator_models::ingress_control::IngressControlState;
use runinator_models::orchestration::IngressAction;
use runinator_models::orchestration::IngressAdmission;
use runinator_models::orchestration::IngressAdmissionClaim;
use runinator_models::orchestration::IngressAdmissionStatus;
use runinator_models::orchestration::IngressEvent;
use runinator_models::orchestration::IngressEventDisposition;
use runinator_models::orchestration::IngressEventRecord;
use runinator_models::orchestration::IngressInboxEntry;
use runinator_models::orchestration::IngressLifecycle;
use runinator_models::orchestration::IngressPolicy;
use runinator_models::orchestration::IngressTarget;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_store::EngineStore;
use runinator_store::roles::{DeliveryStore, IngressStore, RbacStore};
use uuid::Uuid;

/// The admission boundary used by HTTP, broker, or other transport adapters before they start a
/// target. It deliberately does not know how the event was authenticated or which target kind it
/// receives.
#[derive(Clone)]
pub struct IngressOperations<T> {
    store: Arc<T>,
}

impl<T> IngressOperations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self { store }
    }
}

impl<T: IngressStore> IngressOperations<T> {
    pub async fn gate(
        &self,
        target: IngressTarget,
    ) -> Result<Option<ExternalIngressGate>, SendableError> {
        self.store.fetch_external_ingress_gate(target).await
    }

    pub async fn set_gate(
        &self,
        gate: ExternalIngressGate,
    ) -> Result<ExternalIngressGate, SendableError> {
        self.store.put_external_ingress_gate(gate).await
    }

    pub async fn capture_for_review(
        &self,
        target: IngressTarget,
        owner_scope: runinator_models::rbac::ScopeRef,
        mode: ExternalIngressGateMode,
        event: IngressEvent,
    ) -> Result<ExternalIngressCapture, SendableError> {
        self.store
            .capture_external_ingress(
                target,
                owner_scope,
                mode,
                event,
                Utc::now(),
                INGRESS_CONTROL_QUEUE_CAPACITY,
            )
            .await
    }

    pub async fn review_records(
        &self,
        owner_scope: Option<runinator_models::rbac::ScopeRef>,
        target: Option<IngressTarget>,
        state: Option<IngressControlState>,
        limit: i64,
    ) -> Result<Vec<ExternalIngressRecord>, SendableError> {
        self.store
            .fetch_external_ingress_records(owner_scope, target, state, limit)
            .await
    }

    pub async fn review_record(
        &self,
        id: Uuid,
    ) -> Result<Option<ExternalIngressRecord>, SendableError> {
        self.store.fetch_external_ingress_record(id).await
    }

    pub async fn claim_review(
        &self,
        id: Uuid,
        actor: Uuid,
    ) -> Result<Option<ExternalIngressRecord>, SendableError> {
        self.store
            .claim_external_ingress_record(id, actor, Utc::now())
            .await
    }

    pub async fn claim_oldest_review(
        &self,
        target: IngressTarget,
        actor: Uuid,
    ) -> Result<Option<ExternalIngressRecord>, SendableError> {
        self.store
            .claim_oldest_external_ingress_record(target, actor, Utc::now())
            .await
    }

    pub async fn finish_review(
        &self,
        id: Uuid,
        state: IngressControlState,
        error: Option<String>,
    ) -> Result<bool, SendableError> {
        self.store
            .finish_external_ingress_record(id, state, error, Utc::now())
            .await
    }

    pub async fn drop_review(&self, id: Uuid, actor: Uuid) -> Result<bool, SendableError> {
        self.store
            .drop_external_ingress_record(id, actor, Utc::now())
            .await
    }

    /// Acquire a previously unbound correlation key when its policy says to start. `None` means
    /// this event has no unbound-start route; callers must not create a target run in that case.
    pub async fn claim_start(
        &self,
        org_id: Option<Uuid>,
        target: IngressTarget,
        policy: IngressPolicy,
        event: &IngressEvent,
    ) -> Result<Option<IngressAdmissionClaim>, SendableError> {
        policy.validate().map_err(|message| {
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                message,
            )) as SendableError
        })?;
        if event.source.trim().is_empty()
            || event.event_id.trim().is_empty()
            || event.correlation_key.trim().is_empty()
        {
            return Err(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "ingress source, event_id, and correlation_key are required",
            )));
        }
        if policy.action_for_payload(&event.event_type, IngressLifecycle::Unbound, &event.payload)
            != Some(IngressAction::Start)
        {
            return Ok(None);
        }
        let now = Utc::now();
        let admission = IngressAdmission {
            id: None,
            org_id,
            scope: policy.scope.clone(),
            correlation_key: event.correlation_key.clone(),
            generation: 1,
            target,
            status: IngressAdmissionStatus::Active,
            workflow_run_id: None,
            pipeline_run_id: None,
            policy: serde_json::to_value(policy)
                .map(Value::from)
                .map_err(|error| Box::new(error) as SendableError)?,
            created_at: now,
            updated_at: now,
        };
        self.store
            .claim_ingress_admission(admission, Some(event.clone()))
            .await
            .map(Some)
    }

    pub async fn bind_workflow_run(
        &self,
        admission_id: Uuid,
        workflow_run_id: Uuid,
    ) -> Result<bool, SendableError> {
        self.store
            .bind_ingress_workflow_run(admission_id, workflow_run_id, Utc::now())
            .await
    }

    pub async fn bind_pipeline_run(
        &self,
        admission_id: Uuid,
        pipeline_run_id: Uuid,
    ) -> Result<bool, SendableError> {
        self.store
            .bind_ingress_pipeline_run(admission_id, pipeline_run_id, Utc::now())
            .await
    }

    pub async fn settle_workflow_run(&self, workflow_run_id: Uuid) -> Result<bool, SendableError> {
        self.store
            .settle_ingress_workflow_run(workflow_run_id, Utc::now())
            .await
    }

    pub async fn settle_pipeline_run(&self, pipeline_run_id: Uuid) -> Result<bool, SendableError> {
        self.store
            .settle_ingress_pipeline_run(pipeline_run_id, Utc::now())
            .await
    }

    pub async fn release_unbound(&self, admission_id: Uuid) -> Result<bool, SendableError> {
        self.store
            .release_unbound_ingress_admission(admission_id)
            .await
    }

    pub async fn fetch(
        &self,
        org_id: Option<Uuid>,
        scope: String,
        correlation_key: String,
    ) -> Result<Option<IngressAdmission>, SendableError> {
        self.store
            .fetch_ingress_admission(org_id, scope, correlation_key)
            .await
    }

    pub async fn timeline(
        &self,
        admission_id: Uuid,
    ) -> Result<Vec<IngressInboxEntry>, SendableError> {
        self.store.fetch_ingress_events(admission_id).await
    }

    pub async fn duplicate(
        &self,
        admission_id: Uuid,
        event: &IngressEvent,
    ) -> Result<Option<IngressInboxEntry>, SendableError> {
        self.store
            .fetch_ingress_event(admission_id, event.source.clone(), event.event_id.clone())
            .await
    }

    pub async fn persist_event(
        &self,
        admission: &IngressAdmission,
        event: &IngressEvent,
        disposition: IngressEventDisposition,
        queued: bool,
    ) -> Result<IngressEventRecord, SendableError> {
        let admission_id = admission.id.ok_or_else(|| {
            Box::new(std::io::Error::other("stored ingress admission has no id")) as SendableError
        })?;
        self.store
            .record_ingress_event(
                admission_id,
                admission.generation,
                event.clone(),
                disposition,
                queued,
                Utc::now(),
            )
            .await
    }

    pub async fn bind_event_workflow_run(
        &self,
        event_id: Uuid,
        run_id: Uuid,
    ) -> Result<bool, SendableError> {
        self.store
            .bind_ingress_event_result(event_id, Some(run_id), None, Utc::now())
            .await
    }

    pub async fn bind_event_pipeline_run(
        &self,
        event_id: Uuid,
        run_id: Uuid,
    ) -> Result<bool, SendableError> {
        self.store
            .bind_ingress_event_result(event_id, None, Some(run_id), Utc::now())
            .await
    }

    pub async fn requeue_terminal_event(
        &self,
        existing: &IngressAdmission,
        policy: &IngressPolicy,
        event: &IngressEvent,
    ) -> Result<Option<IngressEventRecord>, SendableError> {
        if existing.status != IngressAdmissionStatus::Terminal
            || policy.action_for_payload(
                &event.event_type,
                IngressLifecycle::Terminal,
                &event.payload,
            ) != Some(IngressAction::Requeue)
        {
            return Ok(None);
        }
        let id = existing.id.ok_or_else(|| {
            Box::new(std::io::Error::other("stored ingress admission has no id")) as SendableError
        })?;
        self.store
            .requeue_ingress_event(
                id,
                existing.generation,
                existing.target.clone(),
                serde_json::to_value(policy)
                    .map(Value::from)
                    .map_err(|error| Box::new(error) as SendableError)?,
                event.clone(),
                Utc::now(),
            )
            .await
    }
}

impl<T: DeliveryStore> IngressOperations<T> {
    pub async fn broker_session(
        &self,
        scope: runinator_models::rbac::ScopeRef,
    ) -> Result<Option<runinator_models::ingress_control::BrokerIngressSession>, SendableError>
    {
        self.store.fetch_broker_ingress_session(scope).await
    }

    pub async fn set_broker_session(
        &self,
        session: runinator_models::ingress_control::BrokerIngressSession,
    ) -> Result<runinator_models::ingress_control::BrokerIngressSession, SendableError> {
        self.store.put_broker_ingress_session(session).await
    }

    pub async fn broker_records(
        &self,
        scope: Option<runinator_models::rbac::ScopeRef>,
        state: Option<IngressControlState>,
        limit: i64,
    ) -> Result<Vec<runinator_models::ingress_control::BrokerIngressRecord>, SendableError> {
        self.store
            .fetch_broker_ingress_records(scope, state, limit)
            .await
    }

    pub async fn broker_record(
        &self,
        id: Uuid,
    ) -> Result<Option<runinator_models::ingress_control::BrokerIngressRecord>, SendableError> {
        self.store.fetch_broker_ingress_record(id).await
    }

    pub async fn decide_broker_record(
        &self,
        id: Uuid,
        state: IngressControlState,
        actor: Uuid,
    ) -> Result<bool, SendableError> {
        self.store
            .decide_broker_ingress_record(id, state, actor, Utc::now())
            .await
    }
}

impl<T: IngressStore + RbacStore + EngineStore> IngressOperations<T> {
    pub async fn owner_scope_for_target(
        &self,
        target: &IngressTarget,
    ) -> Result<runinator_models::rbac::ScopeRef, SendableError> {
        use runinator_models::{
            auth::ResourceType,
            rbac::{ScopeKind, ScopeRef},
        };
        let resource_type = match target.kind {
            runinator_models::orchestration::IngressTargetKind::Workflow => ResourceType::Workflow,
            runinator_models::orchestration::IngressTargetKind::Pipeline => ResourceType::Pipeline,
        };
        if let Some(ownership) = self
            .store
            .fetch_resource_ownership(resource_type, target.id)
            .await?
        {
            return Ok(ownership.owner);
        }
        let org_id = match target.kind {
            runinator_models::orchestration::IngressTargetKind::Workflow => self
                .store
                .fetch_workflow(target.id)
                .await?
                .and_then(|value| value.org_id),
            runinator_models::orchestration::IngressTargetKind::Pipeline => self
                .store
                .fetch_pipeline(target.id)
                .await?
                .and_then(|value| value.org_id),
        };
        Ok(org_id
            .and_then(|id| ScopeRef::new(ScopeKind::Organization, Some(id)))
            .unwrap_or(ScopeRef::PLATFORM))
    }
}

impl<T: IngressStore + EngineStore> IngressOperations<T> {
    /// Persist an active/terminal event without changing the admission's owner or generation.
    pub async fn record_event(
        &self,
        admission: &IngressAdmission,
        event: &IngressEvent,
    ) -> Result<(), SendableError> {
        self.persist_event(admission, event, IngressEventDisposition::Recorded, false)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "ingress_operations_tests.rs"]
mod tests;

impl<T: IngressStore + runinator_store::roles::AdapterControlStore> IngressOperations<T> {
    pub async fn approve_review(
        &self,
        id: Uuid,
        actor: Uuid,
        org_id: Option<Uuid>,
    ) -> Result<Option<ExternalIngressRecord>, SendableError> {
        if !self
            .store
            .approve_external_ingress(id, actor, org_id)
            .await?
        {
            return Ok(None);
        }
        self.review_record(id).await
    }
    pub async fn approve_fifo(
        &self,
        target: IngressTarget,
        actor: Uuid,
        org_id: Option<Uuid>,
    ) -> Result<Vec<ExternalIngressRecord>, SendableError> {
        let mut records = self
            .review_records(None, Some(target), Some(IngressControlState::Held), 1000)
            .await?;
        records.sort_by_key(|record| (record.received_at, record.id));
        let mut queued = Vec::new();
        for record in records {
            if let Some(record) = self.approve_review(record.id, actor, org_id).await? {
                queued.push(record)
            }
        }
        Ok(queued)
    }
}
