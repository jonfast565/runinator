//! Optional shared command-line transport settings for native service hosts.
use crate::{
    select_broker_connection, BrokerBuildError, BrokerClientConfig, BrokerConnection,
    BrokerConnectionMode, BrokerConsumerProfile, DEFAULT_BROKER_RELAY_PATH,
};
use clap::Args;

const DEFAULT_BACKEND: &str = "tcp";
const DEFAULT_ENDPOINT: &str = "127.0.0.1:7070";
const DEFAULT_MODE: &str = "direct";
const DEFAULT_EFFECT_TOPIC: &str = "runinator.effects";
const DEFAULT_INFRASTRUCTURE_EFFECT_TOPIC: &str = "runinator.effects.infrastructure";
const DEFAULT_CONTROL_TOPIC: &str = "runinator.control";
const DEFAULT_AGENT_TOPIC: &str = "runinator.agent";
const DEFAULT_EFFECT_RESULT_TOPIC: &str = "runinator.effect-results";
const DEFAULT_WAKE_TOPIC: &str = "runinator.wake";
const DEFAULT_INGRESS_TOPIC: &str = "runinator.ingress";

#[derive(Debug, Clone, Args)]
pub struct BrokerArgs {
    /// Broker backend used for workflow control messages
    #[arg(long, env = "RUNINATOR_BROKER_BACKEND", default_value = DEFAULT_BACKEND)]
    pub broker_backend: String,

    /// Broker endpoint used for workflow control messages
    #[arg(
        long,
        env = "RUNINATOR_BROKER_ENDPOINT",
        default_value = DEFAULT_ENDPOINT
    )]
    pub broker_endpoint: String,

    /// How this process reaches the broker: `direct` (the configured backend) or `relay`
    /// (through the authenticated web-service WebSocket endpoint).
    #[arg(long, env = "RUNINATOR_BROKER_MODE", default_value = DEFAULT_MODE)]
    pub broker_mode: String,

    /// Web-service base URL used only with `--broker-mode relay`.
    #[arg(long, env = "RUNINATOR_SERVICE_URL")]
    pub service_url: Option<String>,

    /// Bearer credential for the web-service broker relay, used only with `--broker-mode relay`.
    #[arg(long, env = "RUNINATOR_API_KEY")]
    pub api_key: Option<String>,

    /// Relay path relative to `--service-url`; override during a staged endpoint migration.
    #[arg(
        long,
        env = "RUNINATOR_BROKER_RELAY_PATH",
        default_value = DEFAULT_BROKER_RELAY_PATH
    )]
    pub broker_relay_path: String,

    /// Kafka effect topic or RabbitMQ effect queue used by direct broker backends
    #[arg(long, default_value = DEFAULT_EFFECT_TOPIC)]
    pub broker_effect_topic: String,

    /// Kafka infrastructure-effect topic or RabbitMQ queue used by direct broker backends
    #[arg(long, default_value = DEFAULT_INFRASTRUCTURE_EFFECT_TOPIC)]
    pub broker_infrastructure_effect_topic: String,

    /// Kafka control topic or RabbitMQ control queue used by direct broker backends
    #[arg(long, default_value = DEFAULT_CONTROL_TOPIC)]
    pub broker_control_topic: String,

    /// Kafka agent topic or RabbitMQ per-replica queue prefix
    #[arg(long, default_value = DEFAULT_AGENT_TOPIC)]
    pub broker_agent_topic: String,

    /// Kafka effect-result topic or RabbitMQ effect-result queue used by direct broker backends
    #[arg(long, default_value = DEFAULT_EFFECT_RESULT_TOPIC)]
    pub broker_effect_result_topic: String,

    /// Kafka wake topic or RabbitMQ wake queue. the engine publishes a timer wake here for every
    /// effect due in the future; it must match the waker's.
    #[arg(long, default_value = DEFAULT_WAKE_TOPIC)]
    pub broker_wake_topic: String,

    /// Kafka ingress topic or RabbitMQ ingress queue. the engine is the sole consumer; it must
    /// match the waker's and the worker's.
    #[arg(long, default_value = DEFAULT_INGRESS_TOPIC)]
    pub broker_ingress_topic: String,
}

impl Default for BrokerArgs {
    fn default() -> Self {
        Self {
            broker_backend: DEFAULT_BACKEND.into(),
            broker_endpoint: DEFAULT_ENDPOINT.into(),
            broker_mode: DEFAULT_MODE.into(),
            broker_effect_topic: DEFAULT_EFFECT_TOPIC.into(),
            broker_infrastructure_effect_topic: DEFAULT_INFRASTRUCTURE_EFFECT_TOPIC.into(),
            broker_control_topic: DEFAULT_CONTROL_TOPIC.into(),
            broker_agent_topic: DEFAULT_AGENT_TOPIC.into(),
            broker_effect_result_topic: DEFAULT_EFFECT_RESULT_TOPIC.into(),
            broker_wake_topic: DEFAULT_WAKE_TOPIC.into(),
            broker_ingress_topic: DEFAULT_INGRESS_TOPIC.into(),
            service_url: None,
            api_key: None,
            broker_relay_path: DEFAULT_BROKER_RELAY_PATH.into(),
        }
    }
}

impl BrokerArgs {
    pub fn mode(&self) -> Result<BrokerConnectionMode, BrokerBuildError> {
        BrokerConnectionMode::parse(&self.broker_mode).ok_or_else(|| BrokerBuildError::Backend {
            backend: self.broker_mode.clone(),
            message: format!("unknown --broker-mode '{}'", self.broker_mode),
        })
    }

    /// Preserve each host's channel opt-ins independently of the selected transport.
    pub fn client_config(
        &self,
        client_id: impl Into<String>,
        profile: BrokerConsumerProfile,
    ) -> BrokerClientConfig {
        BrokerClientConfig {
            backend: self.broker_backend.clone(),
            endpoint: self.broker_endpoint.clone(),
            effect_topic: self.broker_effect_topic.clone(),
            infrastructure_effect_topic: self.broker_infrastructure_effect_topic.clone(),
            control_topic: self.broker_control_topic.clone(),
            effect_result_topic: self.broker_effect_result_topic.clone(),
            agent_topic: matches!(
                profile,
                BrokerConsumerProfile::WorkflowRuntime | BrokerConsumerProfile::Worker
            )
            .then(|| self.broker_agent_topic.clone()),
            wake_topic: matches!(
                profile,
                BrokerConsumerProfile::WorkflowRuntime
                    | BrokerConsumerProfile::Waker
                    | BrokerConsumerProfile::IngressPublisher
            )
            .then(|| self.broker_wake_topic.clone()),
            ingress_topic: Some(self.broker_ingress_topic.clone()),
            client_id: client_id.into(),
            relay_credential: self.api_key.clone(),
        }
    }

    pub fn connection(
        &self,
        client_id: impl Into<String>,
        profile: BrokerConsumerProfile,
    ) -> Result<Box<dyn BrokerConnection>, BrokerBuildError> {
        Ok(select_broker_connection(
            self.mode()?,
            self.client_config(client_id, profile),
            self.service_url.clone().unwrap_or_default(),
            Some(&self.broker_relay_path),
        ))
    }
}

#[cfg(test)]
#[path = "broker_args_tests.rs"]
mod tests;
