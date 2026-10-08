use crate::{defaults::*, BrokerConsumerProfile};

/// Transport-independent settings used by long-running Runinator processes.
///
/// The channel fields are only consumed by direct Kafka/RabbitMQ connections; the wire
/// transports intentionally ignore them. `wake_topic` and `ingress_topic` opt a client into the
/// orchestration channels used by the waker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokerClientConfig {
    pub backend: String,
    pub endpoint: String,
    pub control_topic: String,
    pub agent_topic: Option<String>,
    pub effect_topic: String,
    pub infrastructure_effect_topic: String,
    pub effect_result_topic: String,
    pub client_id: String,
    pub relay_credential: Option<String>,
    pub wake_topic: Option<String>,
    pub ingress_topic: Option<String>,
}

impl BrokerClientConfig {
    /// Default direct transport and channel names, scoped to the channels needed by a host.
    pub fn for_profile(client_id: impl Into<String>, profile: BrokerConsumerProfile) -> Self {
        Self {
            backend: DEFAULT_BACKEND.into(),
            endpoint: DEFAULT_ENDPOINT.into(),
            control_topic: DEFAULT_CONTROL_TOPIC.into(),
            agent_topic: profile
                .needs_agent_channel()
                .then(|| DEFAULT_AGENT_TOPIC.into()),
            effect_topic: DEFAULT_EFFECT_TOPIC.into(),
            infrastructure_effect_topic: DEFAULT_INFRASTRUCTURE_EFFECT_TOPIC.into(),
            effect_result_topic: DEFAULT_EFFECT_RESULT_TOPIC.into(),
            client_id: client_id.into(),
            relay_credential: None,
            wake_topic: profile
                .needs_wake_channel()
                .then(|| DEFAULT_WAKE_TOPIC.into()),
            ingress_topic: Some(DEFAULT_INGRESS_TOPIC.into()),
        }
    }
}
