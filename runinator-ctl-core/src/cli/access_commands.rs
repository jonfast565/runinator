use super::*;

#[derive(Debug, Subcommand)]
pub enum AccessCommands {
    /// Manage grants for any owned resource.
    Grants {
        #[command(subcommand)]
        command: AccessGrantCommands,
    },
    /// Inspect or transfer resource ownership.
    Owner {
        #[command(subcommand)]
        command: AccessOwnerCommands,
    },
}
