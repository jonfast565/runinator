use super::*;

#[derive(Debug, Subcommand)]
pub enum PipelineTriggerCommands {
    List { pipeline: String },
    Apply { pipeline: String, file: PathBuf },
    Delete { id: Uuid },
}
