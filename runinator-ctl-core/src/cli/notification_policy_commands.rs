use super::*;

#[derive(Debug, Subcommand)]
pub enum NotificationPolicyCommands {
    /// List notification policies, optionally for one workflow.
    List {
        #[arg(long)]
        workflow: Option<Uuid>,
    },
    /// Create or update a policy from JSON.
    Apply {
        file: PathBuf,
        #[arg(long)]
        id: Option<Uuid>,
    },
    /// Delete a notification policy.
    Delete { id: Uuid },
}
