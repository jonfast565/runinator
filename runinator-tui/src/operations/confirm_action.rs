use super::*;

#[derive(Clone)]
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
    DeliveryDecision {
        adapter_id: uuid::Uuid,
        delivery_id: uuid::Uuid,
        decision: String,
    },
    DisableSchedule(ScheduleEntry),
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
            Self::DeliveryDecision {
                delivery_id,
                decision,
                ..
            } => format!("{decision} delivery {delivery_id}? y/N"),
            Self::DisableSchedule(entry) => format!(
                "disable schedule {}? y/N",
                entry
                    .id()
                    .map_or_else(|| "unknown".into(), |id| id.to_string())
            ),
        }
    }
}
