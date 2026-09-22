use super::{LaunchForm, MissionLaunchForm, PipelineLaunchForm};
use crate::operations::ScheduleEntry;
use uuid::Uuid;

#[derive(Clone)]
pub(super) enum FormAction {
    Workflow(LaunchForm),
    Pipeline(PipelineLaunchForm),
    Mission(MissionLaunchForm),
    Schedule {
        pipeline: bool,
        owner_id: Option<Uuid>,
        original: Option<ScheduleEntry>,
    },
}
