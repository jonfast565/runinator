//! the broker's concrete transports and external adapters.
//!
//! the [`Broker`] contract, the message/delivery types, and the in-memory backend live in
//! `runinator-broker-core`; this crate adds the backends that need a wire or an external system:
//! the http, TCP, and WS transports, the kafka and rabbitmq adapters, and the [`factory`] that
//! builds one from configuration.
//!
//! a consumer that merely publishes and receives through a `dyn Broker` should depend on
//! `runinator-broker-core` directly instead.

pub mod adapters;
mod broker_client_config;
pub mod connection;
mod defaults;
pub mod dispatch;
mod factory;
pub use broker_client_config::BrokerClientConfig;
#[cfg(feature = "http")]
pub mod http;
pub mod tcp;
pub mod ws;

pub use connection::{
    derive_websocket_relay_url, select_broker_connection, BrokerConnection, BrokerConnectionMode,
    DirectBrokerConnection, WebSocketRelayConnection, DEFAULT_BROKER_RELAY_PATH,
};
pub use factory::{
    build_broker_client, build_kafka_broker, build_rabbitmq_broker, BrokerBuildError,
    BrokerConsumerProfile,
};

#[cfg(feature = "ws")]
use runinator_broker_core::ConnectionState;
#[cfg(any(feature = "kafka", feature = "rabbitmq"))]
use runinator_broker_core::EffectExecutor;
use runinator_broker_core::{
    AgentCommand, AgentDelivery, Broker, BrokerError, ConsumerProfile, ControlCommand,
    ControlDelivery, EffectDelivery, EffectMessage, EffectResultDelivery, EffectResultMessage,
    EventDelivery, EventMessage, IngressDelivery, IngressMessage, WakeDelivery, WakeMessage,
};

#[cfg(feature = "cli")]
mod broker_args;
#[cfg(feature = "cli")]
pub use broker_args::BrokerArgs;
