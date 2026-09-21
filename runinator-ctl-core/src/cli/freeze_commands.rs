use super::*;

#[derive(Debug, Subcommand)]
pub enum FreezeCommands {
    /// List freeze windows.
    List {
        /// Show only the windows in effect right now.
        #[arg(long)]
        active: bool,
    },
    /// Suspend trigger firing over a time range.
    Create {
        name: String,
        /// Start of the window (RFC 3339).
        #[arg(long)]
        from: DateTime<Utc>,
        /// End of the window (RFC 3339).
        #[arg(long)]
        to: DateTime<Utc>,
        /// Freeze one workflow rather than everything in scope.
        #[arg(long)]
        workflow_id: Option<Uuid>,
        /// Freeze one org rather than the whole platform.
        #[arg(long)]
        org_id: Option<Uuid>,
        /// Why the window exists, shown wherever it is listed.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Replace a freeze window from a JSON NewFreezeWindow document.
    Update { window_id: Uuid, file: PathBuf },
    /// Manage private iCalendar subscriptions and exports.
    Calendar {
        #[command(subcommand)]
        command: CalendarCommands,
    },
    /// Remove a freeze window.
    Delete { window_id: Uuid },
}
