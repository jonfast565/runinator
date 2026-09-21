use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkflowEffectOutput {
    Chunk {
        stream: String,
        content: String,
    },
    Artifact {
        artifact: Value,
    },
    /// Structured provider progress retained beside ordinary output chunks. The event kind is
    /// provider-owned; consumers must treat its payload as untrusted display data.
    Progress {
        kind: String,
        payload: Value,
    },
    TerminalInteraction {
        interaction: crate::runs::TerminalInteraction,
    },
}

impl WorkflowEffectOutput {
    pub fn timeline_category(&self) -> WorkflowTimelineCategory {
        match self {
            Self::Chunk { stream, .. } if stream == WORKSPACE_TIMELINE_STREAM => {
                WorkflowTimelineCategory::System
            }
            Self::Chunk { .. }
            | Self::Artifact { .. }
            | Self::Progress { .. }
            | Self::TerminalInteraction { .. } => WorkflowTimelineCategory::User,
        }
    }
}
