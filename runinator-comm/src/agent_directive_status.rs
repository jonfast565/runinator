use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentDirectiveStatus {
    Accepted,
    Completed,
    Failed,
    Unsupported,
}
