use super::*;

#[derive(Debug, Subcommand)]
pub enum CalendarCommands {
    /// Create a private calendar subscription token.
    Subscribe {
        #[arg(long, value_enum, default_value_t = CliCalendarScope::default())]
        scope: CliCalendarScope,
        #[arg(long)]
        org_id: Option<Uuid>,
    },
    /// Revoke a calendar subscription.
    Unsubscribe { subscription_id: Uuid },
    /// Print the calendar URL for a subscription token.
    Url { token: String },
    /// Download a point-in-time iCalendar file.
    Download {
        #[arg(long, value_enum, default_value_t = CliCalendarScope::default())]
        scope: CliCalendarScope,
        #[arg(long)]
        org_id: Option<Uuid>,
        #[arg(short, long)]
        output: PathBuf,
    },
}
