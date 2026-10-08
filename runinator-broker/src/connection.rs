//! Topology selection above the concrete [`crate::Broker`] transports.
//!
//! A runtime can either connect to the broker network directly or use the authenticated web
//! service as a WebSocket relay.  Both paths eventually yield the same [`crate::Broker`] trait
//! object; keeping the choice here stops individual binaries from reimplementing URL rewriting,
//! credential forwarding, and the direct-vs-relay switch.

use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    build_broker_client, Broker, BrokerBuildError, BrokerClientConfig, BrokerConsumerProfile,
};

/// Default path of the authenticated broker relay on `runinator-ws`.
pub const DEFAULT_BROKER_RELAY_PATH: &str = "ws/broker";

/// The network topology a process uses to reach its broker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrokerConnectionMode {
    /// Dial the configured concrete broker backend directly.
    #[default]
    Direct,
    /// Dial `runinator-ws` and forward broker calls over its authenticated WebSocket relay.
    Relay,
}

impl BrokerConnectionMode {
    /// Lowercase configuration spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Relay => "relay",
        }
    }

    /// Parse a command-line or environment spelling.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "direct" => Some(Self::Direct),
            "relay" => Some(Self::Relay),
            _ => None,
        }
    }
}

/// Pick a concrete connection strategy from normal process configuration.
///
/// `service_url` is ignored for a direct connection, so an application may retain an API URL that
/// is unusable as a WebSocket endpoint until it explicitly switches to relay mode.
pub fn select_broker_connection(
    mode: BrokerConnectionMode,
    config: BrokerClientConfig,
    service_url: impl Into<String>,
    relay_path: Option<&str>,
) -> Box<dyn BrokerConnection> {
    match mode {
        BrokerConnectionMode::Direct => Box::new(DirectBrokerConnection::new(config)),
        BrokerConnectionMode::Relay => Box::new(WebSocketRelayConnection::new(
            config,
            service_url,
            relay_path.unwrap_or(DEFAULT_BROKER_RELAY_PATH),
        )),
    }
}

/// Derive a WebSocket relay URL from a web-service base URL.
///
/// The join semantics preserve a path prefix: a service at
/// `https://example.test/runinator/` relays through
/// `wss://example.test/runinator/ws/broker`.
pub fn derive_websocket_relay_url(
    service_url: &str,
    relay_path: &str,
) -> Result<String, BrokerBuildError> {
    let mut url =
        url::Url::parse(service_url).map_err(|err| BrokerBuildError::InvalidEndpoint {
            endpoint: service_url.to_string(),
            message: err.to_string(),
        })?;
    let scheme = match url.scheme() {
        "http" => "ws",
        "https" => "wss",
        other => {
            return Err(BrokerBuildError::InvalidEndpoint {
                endpoint: service_url.to_string(),
                message: format!("unsupported service URL scheme '{other}'"),
            });
        }
    };
    url.set_scheme(scheme)
        .map_err(|_| BrokerBuildError::InvalidEndpoint {
            endpoint: service_url.to_string(),
            message: "cannot set WebSocket scheme".to_string(),
        })?;
    url.join(relay_path.trim_start_matches('/'))
        .map(|url| url.to_string())
        .map_err(|err| BrokerBuildError::InvalidEndpoint {
            endpoint: service_url.to_string(),
            message: err.to_string(),
        })
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;

mod broker_connection;
pub use broker_connection::BrokerConnection;

mod direct_broker_connection;
pub use direct_broker_connection::DirectBrokerConnection;

mod web_socket_relay_connection;
pub use web_socket_relay_connection::WebSocketRelayConnection;
