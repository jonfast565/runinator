use super::*;

#[derive(Debug, Subcommand)]
pub enum AccountCommands {
    /// Show the authenticated profile and effective assignments.
    Show,
    /// Update the current profile from JSON.
    Update { file: PathBuf },
    /// Change the current password from a protected JSON file.
    Password { file: PathBuf },
    /// Manage authenticated sessions.
    Sessions {
        #[command(subcommand)]
        command: AccountSessionCommands,
    },
    /// Manage personal API keys.
    Keys {
        #[command(subcommand)]
        command: PersonalKeyCommands,
    },
}
