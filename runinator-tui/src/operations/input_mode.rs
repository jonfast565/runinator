use super::*;

pub(super) enum InputMode {
    Search(String),
    Command(String),
    ScheduleTarget(String),
    RunFilter {
        pipeline: bool,
        buffer: String,
    },
    ScheduleCron {
        pipeline: bool,
        owner_id: uuid::Uuid,
        original: Option<ScheduleEntry>,
        buffer: String,
    },
    LaunchJson(String),
    LaunchForm(LaunchForm),
    PipelineLaunchJson(String),
    PipelineLaunchForm(PipelineLaunchForm),
    MissionRecipe(String),
    MissionLaunchForm(MissionLaunchForm),
    ReplayStep {
        run_id: uuid::Uuid,
        buffer: String,
    },
    MissionSteer {
        mission_id: uuid::Uuid,
        buffer: String,
    },
    Confirm(ConfirmAction),
}
