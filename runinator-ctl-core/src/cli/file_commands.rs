use super::*;

#[derive(Debug, Subcommand)]
pub enum FileCommands {
    /// List reusable library files.
    List,
    /// Upload a reusable file revision.
    Upload {
        source: PathBuf,
        #[arg(long)]
        path: String,
        #[arg(long)]
        mime_type: Option<String>,
    },
    /// Download file content.
    Download {
        id: Uuid,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Archive a reusable file revision.
    Archive { id: Uuid },
}
