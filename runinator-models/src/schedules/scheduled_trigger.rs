#[allow(unused_imports)]
use super::*;

use crate::pipelines::PipelineTrigger;
use crate::workflows::WorkflowTrigger;

/// the trigger row behind a listed schedule, tagged by the kind of definition it starts.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "trigger", rename_all = "snake_case")]
pub enum ScheduledTrigger {
    Workflow(WorkflowTrigger),
    Pipeline(PipelineTrigger),
}

impl ScheduledTrigger {
    pub fn id(&self) -> Option<Uuid> {
        match self {
            Self::Workflow(trigger) => trigger.id,
            Self::Pipeline(trigger) => trigger.id,
        }
    }

    pub fn enabled(&self) -> bool {
        match self {
            Self::Workflow(trigger) => trigger.enabled,
            Self::Pipeline(trigger) => trigger.enabled,
        }
    }
}
