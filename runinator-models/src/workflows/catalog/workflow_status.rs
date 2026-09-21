use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStatus {
    Queued,
    Running,
    Paused,
    DebugPaused,
    Waiting,
    Parked,
    Sleeping,
    ApprovalRequired,
    InputRequired,
    Blocked,
    Succeeded,
    Failed,
    TimedOut,
    Canceled,
}

impl WorkflowStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            WorkflowStatus::Queued => "queued",
            WorkflowStatus::Running => "running",
            WorkflowStatus::Paused => "paused",
            WorkflowStatus::DebugPaused => "debug_paused",
            WorkflowStatus::Waiting => "waiting",
            WorkflowStatus::Parked => "parked",
            WorkflowStatus::Sleeping => "sleeping",
            WorkflowStatus::ApprovalRequired => "approval_required",
            WorkflowStatus::InputRequired => "input_required",
            WorkflowStatus::Blocked => "blocked",
            WorkflowStatus::Succeeded => "succeeded",
            WorkflowStatus::Failed => "failed",
            WorkflowStatus::TimedOut => "timed_out",
            WorkflowStatus::Canceled => "canceled",
        }
    }

    /// the statuses a run can no longer leave. exposed so sql callers can build an `IN (...)` list
    /// without restating the set and drifting from [`WorkflowStatus::is_terminal`].
    pub const TERMINAL: [WorkflowStatus; 4] = [
        WorkflowStatus::Succeeded,
        WorkflowStatus::Failed,
        WorkflowStatus::TimedOut,
        WorkflowStatus::Canceled,
    ];

    pub fn is_terminal(self) -> bool {
        Self::TERMINAL.contains(&self)
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            WorkflowStatus::Queued
                | WorkflowStatus::Running
                | WorkflowStatus::DebugPaused
                | WorkflowStatus::Waiting
                | WorkflowStatus::Parked
                | WorkflowStatus::Sleeping
                | WorkflowStatus::ApprovalRequired
                | WorkflowStatus::InputRequired
                | WorkflowStatus::Blocked
        )
    }
}

impl TryFrom<&str> for WorkflowStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "queued" => Ok(WorkflowStatus::Queued),
            "running" => Ok(WorkflowStatus::Running),
            "paused" => Ok(WorkflowStatus::Paused),
            "debug_paused" => Ok(WorkflowStatus::DebugPaused),
            "waiting" => Ok(WorkflowStatus::Waiting),
            "parked" => Ok(WorkflowStatus::Parked),
            "sleeping" => Ok(WorkflowStatus::Sleeping),
            "approval_required" => Ok(WorkflowStatus::ApprovalRequired),
            "input_required" => Ok(WorkflowStatus::InputRequired),
            "blocked" => Ok(WorkflowStatus::Blocked),
            "succeeded" => Ok(WorkflowStatus::Succeeded),
            "failed" => Ok(WorkflowStatus::Failed),
            "timed_out" => Ok(WorkflowStatus::TimedOut),
            "canceled" => Ok(WorkflowStatus::Canceled),
            other => Err(format!("Unknown workflow status '{other}'")),
        }
    }
}
