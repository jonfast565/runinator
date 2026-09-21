use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrchestrationCommandStatus {
    Pending,
    Claimed,
    Succeeded,
    Failed,
    Superseded,
}
