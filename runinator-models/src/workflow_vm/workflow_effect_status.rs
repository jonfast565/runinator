use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowEffectStatus {
    Requested,
    Running,
    InputRequired,
    Succeeded,
    Failed,
    /// An external decision declined the step (an approval or input rejection). Distinct from
    /// `Failed` only so the graph can take its `on_reject` edge instead of `on_failure`.
    Rejected,
    TimedOut,
    Canceled,
}

impl WorkflowEffectStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Rejected | Self::TimedOut | Self::Canceled
        )
    }

    pub fn workflow_status(self) -> WorkflowStatus {
        match self {
            Self::Requested | Self::Running => WorkflowStatus::Waiting,
            Self::InputRequired => WorkflowStatus::InputRequired,
            Self::Succeeded => WorkflowStatus::Succeeded,
            Self::Failed | Self::Rejected => WorkflowStatus::Failed,
            Self::TimedOut => WorkflowStatus::TimedOut,
            Self::Canceled => WorkflowStatus::Canceled,
        }
    }
}
