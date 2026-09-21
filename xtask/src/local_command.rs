use super::*;

#[derive(Subcommand)]
pub(super) enum LocalCommand {
    /// Build (unless --skip-build) and start the local stack in the foreground.
    Up(LocalUpArgs),
}
