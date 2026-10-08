//! Durable, provider-neutral ingress admission records.

use std::future::Future;

use chrono::{DateTime, Utc};
use runinator_models::ingress_control::ExternalIngressCapture;
use runinator_models::ingress_control::ExternalIngressGate;
use runinator_models::ingress_control::ExternalIngressGateMode;
use runinator_models::ingress_control::ExternalIngressRecord;
use runinator_models::ingress_control::IngressControlState;
use runinator_models::orchestration::IngressAdmission;
use runinator_models::orchestration::IngressAdmissionClaim;
use runinator_models::orchestration::IngressEvent;
use runinator_models::orchestration::IngressEventDisposition;
use runinator_models::orchestration::IngressEventRecord;
use runinator_models::orchestration::IngressInboxEntry;
use runinator_models::orchestration::IngressPromotion;
use runinator_models::orchestration::IngressTarget;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use uuid::Uuid;

/// Owns the atomic `(organization, scope, correlation key)` admission boundary.
pub trait IngressStore: Send + Sync + 'static {
    fn fetch_external_ingress_gate(
        &self,
        target: IngressTarget,
    ) -> impl Future<Output = Result<Option<ExternalIngressGate>, SendableError>> + Send;

    fn put_external_ingress_gate(
        &self,
        gate: ExternalIngressGate,
    ) -> impl Future<Output = Result<ExternalIngressGate, SendableError>> + Send;

    fn capture_external_ingress_request(
        &self,
        request: runinator_models::ingress_control::ExternalIngressCaptureRequest,
    ) -> impl Future<Output = Result<ExternalIngressCapture, SendableError>> + Send;

    fn capture_external_ingress(
        &self,
        target: IngressTarget,
        owner_scope: runinator_models::rbac::ScopeRef,
        gate_mode: ExternalIngressGateMode,
        event: IngressEvent,
        now: DateTime<Utc>,
        capacity: i64,
    ) -> impl Future<Output = Result<ExternalIngressCapture, SendableError>> + Send {
        self.capture_external_ingress_request(
            runinator_models::ingress_control::ExternalIngressCaptureRequest {
                target,
                owner_scope,
                gate_mode,
                event,
                adapter: None,
                now,
                capacity,
            },
        )
    }

    fn fetch_external_ingress_record(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<ExternalIngressRecord>, SendableError>> + Send;

    fn fetch_external_ingress_records(
        &self,
        owner_scope: Option<runinator_models::rbac::ScopeRef>,
        target: Option<IngressTarget>,
        state: Option<IngressControlState>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<ExternalIngressRecord>, SendableError>> + Send;

    fn claim_external_ingress_record(
        &self,
        id: Uuid,
        reviewed_by: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<ExternalIngressRecord>, SendableError>> + Send;

    fn claim_oldest_external_ingress_record(
        &self,
        target: IngressTarget,
        reviewed_by: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<ExternalIngressRecord>, SendableError>> + Send;

    fn finish_external_ingress_record(
        &self,
        id: Uuid,
        state: IngressControlState,
        error: Option<String>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    fn drop_external_ingress_record(
        &self,
        id: Uuid,
        reviewed_by: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Insert an active admission if no admission exists for this key.  Concurrent callers receive
    /// the same existing record, so only the acquired caller can create a workflow/pipeline run.
    fn claim_ingress_admission(
        &self,
        admission: IngressAdmission,
        initial_event: Option<IngressEvent>,
    ) -> impl Future<Output = Result<IngressAdmissionClaim, SendableError>> + Send;

    fn fetch_ingress_admission(
        &self,
        org_id: Option<Uuid>,
        scope: String,
        correlation_key: String,
    ) -> impl Future<Output = Result<Option<IngressAdmission>, SendableError>> + Send;

    /// List the live admissions owned by one organization. Settings use this to protect config
    /// UUIDs that must continue resolving an active policy snapshot.
    fn fetch_active_ingress_admissions(
        &self,
        org_id: Option<Uuid>,
    ) -> impl Future<Output = Result<Vec<IngressAdmission>, SendableError>> + Send;

    /// Insert the event once and return the original row on a durable deduplication hit.
    fn record_ingress_event(
        &self,
        admission_id: Uuid,
        generation: i64,
        event: IngressEvent,
        disposition: IngressEventDisposition,
        queued: bool,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<IngressEventRecord, SendableError>> + Send;

    fn fetch_ingress_events(
        &self,
        admission_id: Uuid,
    ) -> impl Future<Output = Result<Vec<IngressInboxEntry>, SendableError>> + Send;

    fn fetch_ingress_event(
        &self,
        admission_id: Uuid,
        source: String,
        event_id: String,
    ) -> impl Future<Output = Result<Option<IngressInboxEntry>, SendableError>> + Send;

    fn bind_ingress_event_result(
        &self,
        event_id: Uuid,
        workflow_run_id: Option<Uuid>,
        pipeline_run_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Attach the workflow run created by the caller that acquired this admission. The update is
    /// conditional on its target kind, preventing a workflow start from binding a pipeline slot.
    fn bind_ingress_workflow_run(
        &self,
        admission_id: Uuid,
        workflow_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Attach the pipeline run created by the caller that acquired this admission.
    fn bind_ingress_pipeline_run(
        &self,
        admission_id: Uuid,
        pipeline_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Mark the active admission owning this workflow run terminal. This is idempotent so terminal
    /// notifications can be retried by the engine.
    fn settle_ingress_workflow_run(
        &self,
        workflow_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Mark the active admission owning this pipeline run terminal.
    fn settle_ingress_pipeline_run(
        &self,
        pipeline_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Settle a managed generation by binding identity. Managed pipeline epochs deliberately do
    /// not transfer admission ownership to each replacement pipeline run.
    fn settle_ingress_admission(
        &self,
        admission_id: Uuid,
        generation: i64,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Mark a bound generation terminal and atomically claim/promote its oldest queued child.
    fn settle_and_promote_ingress_workflow_run(
        &self,
        workflow_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<IngressPromotion>, SendableError>> + Send;

    fn settle_and_promote_ingress_pipeline_run(
        &self,
        pipeline_run_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<IngressPromotion>, SendableError>> + Send;

    /// Return a failed promoted event to the FIFO head and restore the admission to terminal.
    fn release_ingress_promotion(
        &self,
        claim_token: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Retry queue startup after a prior claim was released. Claims one terminal admission's FIFO
    /// head without allowing a later child to overtake it.
    fn claim_queued_ingress_event(
        &self,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<IngressPromotion>, SendableError>> + Send;

    /// Remove an acquired admission only while no target run has been bound. Used when the start
    /// operation fails after claiming, so a transient failure cannot permanently block the key.
    fn release_unbound_ingress_admission(
        &self,
        admission_id: Uuid,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Atomically record/deduplicate a terminal requeue event and advance the expected generation.
    fn requeue_ingress_event(
        &self,
        admission_id: Uuid,
        expected_generation: i64,
        target: IngressTarget,
        policy: Value,
        event: IngressEvent,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<IngressEventRecord>, SendableError>> + Send;
}
