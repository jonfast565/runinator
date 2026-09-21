use super::*;

#[derive(Debug, Subcommand)]
pub enum AccountSessionCommands {
    /// List current sessions.
    List,
    /// Revoke one session.
    Revoke { id: Uuid },
    /// Revoke every session except the current one.
    RevokeOthers,
}
