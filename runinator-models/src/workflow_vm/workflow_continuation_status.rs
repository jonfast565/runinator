use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowContinuationStatus {
    Runnable,
    /// Frozen behind an interrupt handler running beside it. Never claimed by a scheduler; the
    /// handler's `resume` is what makes it runnable again.
    Suspended,
    /// Parked by an operator/debugger. Unlike `Waiting`, this continuation is not awaiting an
    /// effect result and can be made runnable again without changing effect state.
    Paused,
    Waiting,
    Joined,
    Succeeded,
    Failed,
    Canceled,
}

impl WorkflowContinuationStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Canceled)
    }
}
