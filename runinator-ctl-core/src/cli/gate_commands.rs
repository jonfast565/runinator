use super::*;

#[derive(Debug, Subcommand)]
pub enum GateCommands {
    /// List gates, optionally filtered by run and status.
    List {
        #[arg(long)]
        run_id: Option<Uuid>,
        #[arg(long)]
        status: Option<String>,
    },
    /// Open a gate with an optional decision reason.
    Open {
        id: Uuid,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Close a gate with an optional decision reason.
    Close {
        id: Uuid,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Delete a gate record.
    Delete { id: Uuid },
}
