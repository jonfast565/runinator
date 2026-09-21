use super::*;

#[derive(Debug, Subcommand)]
pub enum PolicyCommands {
    Show,
    Apply { file: PathBuf },
}
