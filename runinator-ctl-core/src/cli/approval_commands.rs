use super::*;

#[derive(Debug, Subcommand)]
pub enum ApprovalCommands {
    /// List approval requests.
    List {
        /// Only requests raised by one run.
        #[arg(long = "workflow-run-id")]
        workflow_run_id: Option<Uuid>,
        /// Only requests still awaiting a decision.
        #[arg(long)]
        open: bool,
    },
    /// Approve an approval request.
    Approve {
        /// Durable approval effect id.
        id: Uuid,
        /// Note recorded with the decision.
        #[arg(long)]
        message: Option<String>,
        /// Json payload handed back to the workflow.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
    },
    /// Reject an approval request.
    Reject {
        /// Durable approval effect id.
        id: Uuid,
        /// Note recorded with the decision.
        #[arg(long)]
        message: Option<String>,
        /// Json payload handed back to the workflow.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
    },
}
