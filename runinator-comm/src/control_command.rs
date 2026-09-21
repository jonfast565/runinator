#[allow(unused_imports)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlCommand {
    pub workflow_run_id: Uuid,
    pub effect_id: Uuid,
    pub target: ActionTarget,
    pub action: ControlAction,
}

impl ControlCommand {
    pub fn for_effect(workflow_run_id: Uuid, effect_id: Uuid, action: ControlAction) -> Self {
        Self {
            workflow_run_id,
            effect_id,
            target: ActionTarget::Any,
            action,
        }
    }

    pub fn for_terminal(
        workflow_run_id: Uuid,
        effect_id: Uuid,
        control: ProviderTerminalControl,
    ) -> Self {
        Self {
            workflow_run_id,
            effect_id,
            target: ActionTarget::Any,
            action: ControlAction::Terminal { control },
        }
    }

    pub fn targeting_replica(mut self, replica_id: Uuid) -> Self {
        self.target = ActionTarget::Replica { replica_id };
        self
    }
}
