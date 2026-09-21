use super::*;

#[derive(Debug, Subcommand)]
pub enum NotificationCommands {
    /// List inbox notifications.
    List {
        #[arg(long)]
        unread: bool,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
    /// Mark one notification read.
    Read { id: Uuid },
    /// Mark every notification read.
    ReadAll,
    /// Dismiss one notification.
    Delete { id: Uuid },
    /// Apply one notification interaction action.
    Action {
        id: Uuid,
        action: String,
        #[arg(long)]
        input: Option<PathBuf>,
    },
    /// Manage notification policies.
    Policies {
        #[command(subcommand)]
        command: NotificationPolicyCommands,
    },
}
