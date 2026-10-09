use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressControlState {
    Held,
    Approved,
    Applying,
    Applied,
    Dropped,
    Failed,
}

impl IngressControlState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Approved => "approved",
            Self::Applying => "applying",
            Self::Applied => "applied",
            Self::Dropped => "dropped",
            Self::Failed => "failed",
        }
    }
}
