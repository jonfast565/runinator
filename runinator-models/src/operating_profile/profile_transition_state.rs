#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileTransitionState {
    Requested,
    Preflight,
    Draining,
    ReconfiguringEdge,
    Succeeded,
    Failed,
    Cancelled,
}

impl ProfileTransitionState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}
