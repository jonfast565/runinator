use super::*;

/// durable server-side lifecycle for one replica directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentDirectiveState {
    Pending,
    Published,
    Accepted,
    Completed,
    Failed,
    Unsupported,
    Expired,
}
