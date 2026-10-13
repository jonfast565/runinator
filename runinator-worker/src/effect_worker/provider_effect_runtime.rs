#[allow(unused_imports)]
use super::*;

pub(crate) struct ProviderEffectRuntime {
    pub broker: Arc<dyn Broker>,
    pub profile: ConsumerProfile,
    pub api_client: Arc<dyn WorkerControlPlane>,
    pub providers: ProviderFactory,
    pub max_concurrent_effects: usize,
    pub shutdown_grace: Duration,
    pub in_flight: Arc<crate::worker::InFlightEffects>,
    pub result_outbox: Arc<dyn crate::agent::outbox::ResultOutbox>,
    pub shutdown: Arc<Notify>,
    pub events: Arc<dyn crate::events::WorkerEventSink>,
    pub drained: Arc<AtomicBool>,
}
