use super::{LaunchForm, MissionLaunchForm, PipelineLaunchForm};
use crate::operations::ScheduleEntry;
use uuid::Uuid;

pub(crate) enum FormSubmission {
    Workflow(LaunchForm),
    Pipeline(PipelineLaunchForm),
    Mission(MissionLaunchForm),
    Schedule {
        owner: Option<String>,
        pipeline: bool,
        owner_id: Option<Uuid>,
        original: Option<ScheduleEntry>,
        expression: String,
        timezone: String,
    },
}
