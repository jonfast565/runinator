use super::*;

#[derive(Debug, Subcommand)]
pub enum OrchestrationOperationCommands {
    /// List external operations for an orchestration.
    List { id: Uuid },
    /// Resolve an external operation from an operator receipt.
    Resolve {
        id: Uuid,
        operation_id: Uuid,
        #[arg(value_enum)]
        resolution: CliOperationResolution,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        receipt: Option<PathBuf>,
    },
}
