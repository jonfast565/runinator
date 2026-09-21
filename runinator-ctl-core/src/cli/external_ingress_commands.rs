use super::*;

#[derive(Debug, Subcommand)]
pub enum ExternalIngressCommands {
    /// List direct ingress inbox records.
    List {
        #[arg(long)]
        target_kind: Option<String>,
        #[arg(long)]
        target_id: Option<Uuid>,
        #[arg(long)]
        state: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
    /// Set a workflow or pipeline ingress gate mode.
    Configure {
        target_kind: String,
        target_id: Uuid,
        #[arg(value_enum)]
        mode: CliInspectionMode,
    },
    /// Approve one held inbox record.
    Approve { id: Uuid },
    /// Drop one held inbox record.
    Drop { id: Uuid },
    /// Release paused records for a workflow or pipeline.
    Release {
        target_kind: String,
        target_id: Uuid,
    },
}
