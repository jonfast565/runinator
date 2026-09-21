use super::*;

pub(super) enum InputMode {
    Search(String),
    LaunchJson(String),
    LaunchForm(LaunchForm),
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
