#[allow(unused_imports)]
use super::*;

pub(super) struct ProviderEffectContext {
    pub(super) broker: Arc<dyn Broker>,
    pub(super) consumer: String,
    pub(super) executor_replica_id: Option<Uuid>,
    pub(super) api_client: Arc<dyn WorkerControlPlane>,
    pub(super) providers: ProviderFactory,
    pub(super) cache: Arc<PackageCache>,
    pub(super) in_flight: Arc<crate::worker::InFlightEffects>,
    pub(super) result_outbox: Arc<dyn crate::agent::outbox::ResultOutbox>,
    pub(super) events: Arc<dyn crate::events::WorkerEventSink>,
}
