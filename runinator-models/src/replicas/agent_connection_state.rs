use super::*;

/// lifecycle state reported by an externally hosted worker under `attributes.status`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentConnectionState {
    #[default]
    Stopped,
    Registering,
    Connecting,
    Connected,
    Draining,
    Reconnecting,
    /// the reconnect budget is spent: the agent gave up and stopped its lifecycle. distinct from
    /// `Stopped`, which is an operator-requested stop.
    Disconnected,
    ReenrollmentRequired,
}
