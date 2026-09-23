use super::*;

#[derive(Clone)]
pub(super) enum InputMode {
    Search(String),
    Command(String),
    Form(FormEditor),
    RunFilter {
        pipeline: bool,
        buffer: String,
    },
    LaunchJson(String),
    PipelineLaunchJson(String),
    MissionRecipe(String),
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
