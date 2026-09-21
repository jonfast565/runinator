use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkspaceOrigin {
    Workflow {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        attempt: u32,
    },
    Import {
        transfer_id: Uuid,
        format: String,
    },
}

impl WorkspaceOrigin {
    pub fn effect_id(&self) -> Option<Uuid> {
        match self {
            Self::Workflow { effect_id, .. } => Some(*effect_id),
            Self::Import { .. } => None,
        }
    }
}
