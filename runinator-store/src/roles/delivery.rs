//! delivery hygiene: the dead-letter log and the idempotency-key ledger.
//!
//! one of the role traits `DatabaseImpl` composes. the action-dispatch outbox this file was named
//! for is gone — the vm's effect dispatches live in [`super::WorkflowVmStore`] — but a worker still
//! needs somewhere to record an undeliverable payload and to claim a key exactly once.

use std::future::Future;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use runinator_models::ingress_control::BrokerIngressCapture;
use runinator_models::ingress_control::BrokerIngressCaptureRequest;
use runinator_models::ingress_control::BrokerIngressRecord;
use runinator_models::ingress_control::BrokerIngressSession;
use runinator_models::ingress_control::BrokerMessageRecord;
use runinator_models::ingress_control::IngressControlState;
use runinator_models::orchestration::IdempotencyClaim;
use runinator_models::rbac::ScopeRef;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;

/// Core persistence operations for Runinator.
/// At-least-once delivery plumbing: the action-dispatch outbox, idempotency claims, and dead letters.
pub trait DeliveryStore: Send + Sync + 'static {
    fn fetch_broker_ingress_session(
        &self,
        scope: ScopeRef,
    ) -> impl Future<Output = Result<Option<BrokerIngressSession>, SendableError>> + Send;

    fn put_broker_ingress_session(
        &self,
        session: BrokerIngressSession,
    ) -> impl Future<Output = Result<BrokerIngressSession, SendableError>> + Send;

    fn capture_broker_ingress(
        &self,
        request: BrokerIngressCaptureRequest,
    ) -> impl Future<Output = Result<BrokerIngressCapture, SendableError>> + Send;

    fn fetch_broker_ingress_record(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<BrokerIngressRecord>, SendableError>> + Send;

    fn fetch_broker_ingress_records(
        &self,
        scope: Option<ScopeRef>,
        state: Option<IngressControlState>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<BrokerIngressRecord>, SendableError>> + Send;

    fn decide_broker_ingress_record(
        &self,
        id: Uuid,
        state: IngressControlState,
        reviewed_by: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    fn claim_approved_broker_ingress(
        &self,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<BrokerIngressRecord>, SendableError>> + Send;

    fn finish_broker_ingress_record(
        &self,
        id: Uuid,
        state: IngressControlState,
        error: Option<String>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    fn purge_broker_ingress_records_before(
        &self,
        cutoff: DateTime<Utc>,
    ) -> impl Future<Output = Result<u64, SendableError>> + Send;

    /// Append an engine-side observation of a broker message. This is a best-effort diagnostic
    /// trail; the caller must not fail the live broker operation when the trace cannot be stored.
    fn record_broker_message(
        &self,
        record: BrokerMessageRecord,
    ) -> impl Future<Output = Result<(), SendableError>> + Send;

    /// Fetch broker observations, newest first. A pipeline-run filter includes all of its member
    /// workflow runs, while a workflow-run filter is exact.
    fn fetch_broker_messages(
        &self,
        workflow_run_id: Option<Uuid>,
        pipeline_run_id: Option<Uuid>,
        adapter_id: Option<Uuid>,
        channel: Option<String>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<BrokerMessageRecord>, SendableError>> + Send;

    /// Bound the diagnostic trace independently of the execution history it explains.
    fn purge_broker_messages_before(
        &self,
        cutoff: DateTime<Utc>,
    ) -> impl Future<Output = Result<u64, SendableError>> + Send;

    /// Remove one diagnostic channel's expired records without shortening other broker traces.
    fn purge_broker_message_channel_before(
        &self,
        channel: String,
        cutoff: DateTime<Utc>,
    ) -> impl Future<Output = Result<u64, SendableError>> + Send;

    /// Keep the newest records in one channel within a retained serialized-payload budget.
    fn trim_broker_message_channel_to_bytes(
        &self,
        channel: String,
        max_bytes: u64,
    ) -> impl Future<Output = Result<u64, SendableError>> + Send;

    /// Persist a dead-lettered broker message for later inspection/replay.
    fn record_dead_letter(
        &self,
        record: Value,
    ) -> impl Future<Output = Result<Value, SendableError>> + Send;

    /// Fetch dead-letter rows, newest first, with an optional channel filter.
    fn fetch_dead_letters(
        &self,
        channel: Option<String>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<Value>, SendableError>> + Send;

    /// Store a result for an idempotency key.
    fn put_idempotency_key(
        &self,
        scope: String,
        key: String,
        result: Value,
    ) -> impl Future<Output = Result<Value, SendableError>> + Send;

    /// Fetch the result for an idempotency key if it exists.
    fn fetch_idempotency_key(
        &self,
        scope: String,
        key: String,
    ) -> impl Future<Output = Result<Option<Value>, SendableError>> + Send;

    /// Reserve an idempotency key for an action node before its provider is invoked. Decides in one
    /// statement, so of two concurrent claimants exactly one is `Acquired`. Returns `Completed` when
    /// an execution already finished under this key (the caller replays that result instead of
    /// executing), and `Held` when a *different* node run owns an unfinished reservation. A caller
    /// re-claiming its own unfinished reservation is `Acquired` again: a redelivery of the same node
    /// run may have crashed before doing any work, and refusing it would strand the node. A
    /// reservation older than `stale_before` is likewise takeable, so a worker that died holding one
    /// does not block the key forever.
    fn claim_idempotency_key(
        &self,
        scope: String,
        key: String,
        owner_effect_id: Uuid,
        now: DateTime<Utc>,
        stale_before: DateTime<Utc>,
    ) -> impl Future<Output = Result<IdempotencyClaim, SendableError>> + Send;

    /// Record a completed execution against a key the caller reserved, making it replayable. A no-op
    /// unless `owner_effect_id` still owns the reservation, so a late write from a superseded
    /// claimant cannot overwrite the winner's result.
    fn complete_idempotency_key(
        &self,
        scope: String,
        key: String,
        owner_effect_id: Uuid,
        result: Value,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Free the caller's own unfinished reservation, so a non-success outcome does not hold the key
    /// for the whole staleness window. A no-op unless the caller still owns an uncompleted row, so it
    /// can never clear a recorded result or another claimant's live reservation.
    fn release_idempotency_key(
        &self,
        scope: String,
        key: String,
        owner_effect_id: Uuid,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;
}
