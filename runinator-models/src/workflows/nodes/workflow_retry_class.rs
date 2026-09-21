use super::*;

/// classifies which terminal statuses a node is willing to retry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowRetryClass {
    /// retry both `Failed` and `TimedOut` (the historical behavior).
    #[default]
    Any,
    /// retry `Failed` only; let a timeout fall straight through to its transition.
    Failure,
    /// retry `TimedOut` only; let an outright failure fall straight through.
    Timeout,
}

impl WorkflowRetryClass {
    /// true when a node run ending in `status` is eligible for retry under this policy.
    pub fn retryable(&self, status: WorkflowStatus) -> bool {
        match self {
            Self::Any => matches!(status, WorkflowStatus::Failed | WorkflowStatus::TimedOut),
            Self::Failure => status == WorkflowStatus::Failed,
            Self::Timeout => status == WorkflowStatus::TimedOut,
        }
    }
}
