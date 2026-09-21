use super::*;

#[derive(Debug, Subcommand)]
pub enum PipelineOwnerCommands {
    Show {
        pipeline: String,
    },
    Set {
        pipeline: String,
        #[arg(long)]
        org: Option<Uuid>,
    },
}
