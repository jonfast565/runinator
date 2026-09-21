use super::*;

#[derive(Debug, Subcommand)]
pub enum AdminUserCommands {
    List,
    Create { file: PathBuf },
    Update { id: Uuid, file: PathBuf },
    Delete { id: Uuid },
    Teams { id: Uuid },
}
