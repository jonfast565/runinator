#[allow(unused_imports)]
use super::*;

/// the inputs that decide which broker connection strategy a host uses. resolved through
/// [`runinator_broker::BrokerConnection`] into a [`BrokerConfig`] plus a human description, which
/// is what both hosts display.
#[derive(Debug, Clone)]
pub struct BrokerSelection {
    pub mode: BrokerMode,
    /// used to derive the relay URL in [`BrokerMode::Relay`]; ignored in `Direct`.
    pub service_url: String,
    pub client: BrokerClientConfig,
    pub relay_path: Option<String>,
}

impl BrokerSelection {
    /// resolve to the broker config to build, and a description such as
    /// `relay via wss://host/ws/broker` or `direct tcp @ 10.0.0.4:7070`.
    pub fn resolve(self) -> Result<(BrokerConfig, String), SendableError> {
        let connection = select_broker_connection(
            self.mode,
            self.client,
            self.service_url,
            self.relay_path.as_deref(),
        );
        let client = connection.client_config()?;
        let description = connection.description()?;

        Ok((client.into(), description))
    }
}
