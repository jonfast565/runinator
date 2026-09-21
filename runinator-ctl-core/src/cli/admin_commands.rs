use super::*;

#[derive(Debug, Subcommand)]
pub enum AdminCommands {
    /// Manage platform users.
    Users {
        #[command(subcommand)]
        command: AdminUserCommands,
    },
    /// Manage teams and membership.
    Teams {
        #[command(subcommand)]
        command: AdminTeamCommands,
    },
    /// Manage service and platform API keys.
    ApiKeys {
        #[command(subcommand)]
        command: AdminApiKeyCommands,
    },
    /// Manage authentication refresh policy.
    AuthSettings {
        #[command(subcommand)]
        command: PolicyCommands,
    },
    /// Manage server runtime, retention, and telemetry policy.
    ServerSettings {
        #[command(subcommand)]
        command: PolicyCommands,
    },
    /// Manage foreign-language runtime definitions.
    Runtimes {
        #[command(subcommand)]
        command: RuntimePolicyCommands,
    },
}
