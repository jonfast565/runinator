use super::*;

/// which broker transport this agent uses — orthogonal to it being a "desktop" worker: a cloud
/// worker can just as well relay through `runinator-ws` (e.g. no direct network path to the
/// broker), and a desktop machine on the trusted network can just as well connect directly.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BrokerMode {
    /// relay through `runinator-ws`'s `/ws/broker` endpoint (derived from `service_url`).
    /// the safe default for a machine that shouldn't (or can't) reach the broker directly.
    #[default]
    Relay,
    /// connect straight to a broker backend (`direct_broker_backend`/`direct_broker_endpoint`) —
    /// for a machine that's actually on the trusted network and wants to skip the relay hop.
    Direct,
}

impl From<BrokerMode> for runinator_worker::BrokerMode {
    fn from(mode: BrokerMode) -> Self {
        match mode {
            BrokerMode::Relay => runinator_worker::BrokerMode::Relay,
            BrokerMode::Direct => runinator_worker::BrokerMode::Direct,
        }
    }
}

impl BrokerMode {
    /// parse a CLI/env spelling; `None` when unrecognized so a caller can keep the persisted value.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "relay" => Some(BrokerMode::Relay),
            "direct" => Some(BrokerMode::Direct),
            _ => None,
        }
    }
}
