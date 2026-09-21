use super::*;

/// A desktop agent's local approval for one exact execution-profile configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProfileApprovalState {
    Approved,
    ApprovalRequired,
}

impl ExecutionProfileApprovalState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::ApprovalRequired => "approval_required",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "approved" => Self::Approved,
            _ => Self::ApprovalRequired,
        }
    }
}
