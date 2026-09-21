use super::*;

#[derive(Debug, Subcommand)]
pub enum OrchestrationDebugCommands {
    /// Show the current debug control for a pipeline.
    Show { pipeline: Uuid },
    /// Pause orchestration processing for a pipeline.
    Pause { pipeline: Uuid },
    /// Resume orchestration processing for a pipeline.
    Resume { pipeline: Uuid },
    /// Process one orchestration step while paused.
    Step { pipeline: Uuid },
}
