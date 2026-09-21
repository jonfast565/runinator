use super::*;

/// The operator intent a desktop agent may perform for an execution profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProfileOperationKind {
    DryRun,
    Refresh,
}

impl ExecutionProfileOperationKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry_run",
            Self::Refresh => "refresh",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "refresh" => Self::Refresh,
            _ => Self::DryRun,
        }
    }
}
