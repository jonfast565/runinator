use super::*;

#[derive(Clone)]
pub(super) enum ScheduleEntry {
    Workflow(WorkflowTrigger),
    Pipeline(PipelineTrigger),
}

impl ScheduleEntry {
    pub(super) fn id(&self) -> Option<uuid::Uuid> {
        match self {
            Self::Workflow(trigger) => trigger.id,
            Self::Pipeline(trigger) => trigger.id,
        }
    }

    pub(super) fn enabled(&self) -> bool {
        match self {
            Self::Workflow(trigger) => trigger.enabled,
            Self::Pipeline(trigger) => trigger.enabled,
        }
    }

    pub(super) fn owner_id(&self) -> uuid::Uuid {
        match self {
            Self::Workflow(trigger) => trigger.workflow_id,
            Self::Pipeline(trigger) => trigger.pipeline_id,
        }
    }

    pub(super) fn next_execution(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        match self {
            Self::Workflow(trigger) => trigger.next_execution,
            Self::Pipeline(trigger) => trigger.next_execution,
        }
    }
}
