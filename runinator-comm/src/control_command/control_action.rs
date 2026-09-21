use super::*;

/// An operation addressed to one in-flight provider effect.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlAction {
    Cancel,
    Pause,
    Resume,
    Terminal { control: ProviderTerminalControl },
}

impl ControlAction {
    pub fn kind(&self) -> ControlKind {
        match self {
            Self::Cancel => ControlKind::Cancel,
            Self::Pause => ControlKind::Pause,
            Self::Resume => ControlKind::Resume,
            Self::Terminal { .. } => ControlKind::Terminal,
        }
    }
}
