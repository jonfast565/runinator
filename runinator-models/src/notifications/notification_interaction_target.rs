use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationInteractionTarget {
    Effect {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        attempt: u32,
    },
    Signal {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        attempt: u32,
        name: String,
    },
    Terminal {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        attempt: u32,
    },
}

impl NotificationInteractionTarget {
    pub fn workflow_run_id(&self) -> Uuid {
        match self {
            Self::Effect {
                workflow_run_id, ..
            }
            | Self::Signal {
                workflow_run_id, ..
            }
            | Self::Terminal {
                workflow_run_id, ..
            } => *workflow_run_id,
        }
    }

    pub fn effect_id(&self) -> Uuid {
        match self {
            Self::Effect { effect_id, .. }
            | Self::Signal { effect_id, .. }
            | Self::Terminal { effect_id, .. } => *effect_id,
        }
    }

    pub fn attempt(&self) -> u32 {
        match self {
            Self::Effect { attempt, .. }
            | Self::Signal { attempt, .. }
            | Self::Terminal { attempt, .. } => *attempt,
        }
    }
}
