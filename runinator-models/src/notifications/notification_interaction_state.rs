use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationInteractionState {
    Open,
    Resolved,
    Stale,
}

impl NotificationInteractionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
            Self::Stale => "stale",
        }
    }
}

impl TryFrom<&str> for NotificationInteractionState {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "open" => Ok(Self::Open),
            "resolved" => Ok(Self::Resolved),
            "stale" => Ok(Self::Stale),
            other => Err(format!("unknown notification interaction state '{other}'")),
        }
    }
}
