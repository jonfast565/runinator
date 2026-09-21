use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProfileHealth {
    #[default]
    Unpublished,
    Testing,
    Ready,
    Expiring,
    Expired,
    Error,
    Disabled,
}

impl ExecutionProfileHealth {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unpublished => "unpublished",
            Self::Testing => "testing",
            Self::Ready => "ready",
            Self::Expiring => "expiring",
            Self::Expired => "expired",
            Self::Error => "error",
            Self::Disabled => "disabled",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "testing" => Self::Testing,
            "ready" => Self::Ready,
            "expiring" => Self::Expiring,
            "expired" => Self::Expired,
            "error" => Self::Error,
            "disabled" => Self::Disabled,
            _ => Self::Unpublished,
        }
    }
}
