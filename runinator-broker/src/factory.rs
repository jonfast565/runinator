use std::sync::Arc;
use std::{error::Error, fmt};

use crate::{
    adapters::{kafka::KafkaBrokerConfig, rabbitmq::RabbitMqBrokerConfig},
    Broker, BrokerError,
};

/// Transport-independent settings used by long-running Runinator processes.
///
/// The channel fields are only consumed by direct Kafka/RabbitMQ connections; the wire
/// transports intentionally ignore them. `wake_topic` and `ingress_topic` opt a client into the
/// orchestration channels used by the waker.
#[derive(Debug, Clone)]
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

mod broker_consumer_profile;
pub use self::broker_consumer_profile::BrokerConsumerProfile;

mod broker_build_error;
pub use self::broker_build_error::BrokerBuildError;

/// Construct, validate, and instrument a broker client for a long-running process.
pub async fn build_broker_client(
    config: &BrokerClientConfig,
    profile: BrokerConsumerProfile,
) -> Result<Arc<dyn Broker>, BrokerBuildError> {
    let effect_channel = match config.backend.as_str() {
        "kafka" | "rabbitmq" => config.effect_topic.as_str(),
        _ => "",
    };
    if profile.needs_workflow_effect_channels() {
        runinator_broker_core::ensure_named_workflow_effect_channel(
            &config.backend,
            effect_channel,
        )
        .map_err(|err| BrokerBuildError::Capability {
            backend: config.backend.clone(),
            message: err.to_string(),
        })?;
    }

    let broker: Arc<dyn Broker> = match config.backend.as_str() {
        #[cfg(feature = "http")]
        "http" => {
            let url = reqwest::Url::parse(&config.endpoint).map_err(|err| {
                BrokerBuildError::InvalidEndpoint {
                    endpoint: config.endpoint.clone(),
                    message: err.to_string(),
                }
            })?;
            let client =
                reqwest::Client::builder()
                    .build()
                    .map_err(|err| BrokerBuildError::Backend {
                        backend: config.backend.clone(),
                        message: err.to_string(),
                    })?;
            Arc::new(crate::http::client::HttpBroker::new(url, client))
        }
        #[cfg(feature = "ws")]
        "ws" => Arc::new(crate::ws::client::WsBroker::connect(
            config.endpoint.clone(),
            config.relay_credential.clone(),
        )),
        #[cfg(not(feature = "ws"))]
        "ws" => {
            return Err(BrokerBuildError::Backend {
                backend: "ws".into(),
                message: "feature is not enabled".into(),
            });
        }
        "in-memory" => Arc::new(runinator_broker_core::in_memory::InMemoryBroker::new()),
        #[cfg(feature = "tcp")]
        "tcp" => Arc::new(crate::tcp::client::TcpBroker::new(config.endpoint.clone())),
        "kafka" => {
            build_kafka_broker(kafka_config(config)).map_err(|err| BrokerBuildError::Backend {
                backend: config.backend.clone(),
                message: err.to_string(),
            })?
        }
        "rabbitmq" => build_rabbitmq_broker(rabbitmq_config(config))
            .await
            .map_err(|err| BrokerBuildError::Backend {
                backend: config.backend.clone(),
                message: err.to_string(),
            })?,
        other => return Err(BrokerBuildError::UnknownBackend(other.to_string())),
    };

    if profile.needs_workflow_effect_channels() {
        runinator_broker_core::ensure_workflow_effect_channels_supported(
            &config.backend,
            broker.as_ref(),
        )
        .map_err(|err| BrokerBuildError::Capability {
            backend: config.backend.clone(),
            message: err.to_string(),
        })?;
    }
    Ok(runinator_broker_core::instrument(
        broker,
        config.backend.clone(),
    ))
}

fn kafka_config(config: &BrokerClientConfig) -> KafkaBrokerConfig {
    let base = KafkaBrokerConfig::new(config.endpoint.clone())
        .with_control_topic(config.control_topic.clone())
        .with_effect_topics(
            config.effect_topic.clone(),
            config.infrastructure_effect_topic.clone(),
            config.effect_result_topic.clone(),
        )
        .with_client_id(config.client_id.clone());
    let base = match &config.agent_topic {
        Some(agent) => base.with_agent_topic(agent.clone()),
        None => base,
    };
    let base = match &config.wake_topic {
        Some(wake) => base.with_wake_topic(wake.clone()),
        None => base,
    };
    match &config.ingress_topic {
        Some(ingress) => base.with_ingress_topic(ingress.clone()),
        None => base,
    }
}

fn rabbitmq_config(config: &BrokerClientConfig) -> RabbitMqBrokerConfig {
    let base = RabbitMqBrokerConfig::new(config.endpoint.clone())
        .with_control_queue(config.control_topic.clone())
        .with_effect_queues(
            config.effect_topic.clone(),
            config.infrastructure_effect_topic.clone(),
            config.effect_result_topic.clone(),
        )
        .with_client_id(config.client_id.clone());
    let base = match &config.agent_topic {
        Some(agent) => base.with_agent_queue_prefix(agent.clone()),
        None => base,
    };
    let base = match &config.wake_topic {
        Some(wake) => base.with_wake_queue(wake.clone()),
        None => base,
    };
    match &config.ingress_topic {
        Some(ingress) => base.with_ingress_queue(ingress.clone()),
        None => base,
    }
}

// construct a kafka-backed broker, or fail when the kafka feature is disabled.
#[cfg(feature = "kafka")]
pub fn build_kafka_broker(config: KafkaBrokerConfig) -> Result<Arc<dyn Broker>, BrokerError> {
    Ok(Arc::new(crate::adapters::kafka::KafkaBroker::new(config)?))
}

#[cfg(not(feature = "kafka"))]
pub fn build_kafka_broker(_config: KafkaBrokerConfig) -> Result<Arc<dyn Broker>, BrokerError> {
    Err(BrokerError::FeatureDisabled("kafka"))
}

// construct a rabbitmq-backed broker, or fail when the rabbitmq feature is disabled.
#[cfg(feature = "rabbitmq")]
pub async fn build_rabbitmq_broker(
    config: RabbitMqBrokerConfig,
) -> Result<Arc<dyn Broker>, BrokerError> {
    Ok(Arc::new(
        crate::adapters::rabbitmq::RabbitMqBroker::connect(config).await?,
    ))
}

#[cfg(not(feature = "rabbitmq"))]
pub async fn build_rabbitmq_broker(
    _config: RabbitMqBrokerConfig,
) -> Result<Arc<dyn Broker>, BrokerError> {
    Err(BrokerError::FeatureDisabled("rabbitmq"))
}

#[cfg(test)]
#[path = "factory_tests.rs"]
mod tests;
