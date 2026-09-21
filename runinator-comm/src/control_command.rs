#[allow(unused_imports)]
use super::*;

mod control_action;
pub use self::control_action::ControlAction;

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
