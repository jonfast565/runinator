use super::*;

#[derive(Debug, Subcommand)]
pub enum AdminApiKeyCommands {
    List,
    Create { file: PathBuf },
    Update { id: Uuid, file: PathBuf },
    Rotate { id: Uuid },
    Revoke { id: Uuid },
}
