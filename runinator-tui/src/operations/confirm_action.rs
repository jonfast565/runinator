use super::*;

pub(super) enum ConfirmAction {
    Cancel(uuid::Uuid),
    CancelPipeline(uuid::Uuid),
    DisableWorkflow(uuid::Uuid),
    DisablePipeline(uuid::Uuid),
    ScaleDown {
        request: ScaleNodesRequest,
        name: String,
    },
    Replay {
        run_id: uuid::Uuid,
        options: ReplayOptions,
        summary: String,
    },
    CancelMission(uuid::Uuid),
}

impl ConfirmAction {
    pub(super) fn prompt(&self) -> String {
        match self {
            Self::Cancel(id) => format!("cancel run {id}? y/N"),
            Self::CancelPipeline(id) => format!("cancel pipeline run {id}? y/N"),
            Self::DisableWorkflow(id) => format!("disable workflow {id}? y/N"),
            Self::DisablePipeline(id) => format!("disable pipeline {id}? y/N"),
            Self::ScaleDown { request, name } => {
                format!("scale {name} down to {}? y/N", request.desired)
            }
            Self::Replay { summary, .. } => format!("acknowledge replay review: {summary}? y/N"),
            Self::CancelMission(id) => format!("cancel mission {id}? y/N"),
        }
    }
}
