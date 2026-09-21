use super::*;

#[derive(Debug, Subcommand)]
pub enum NamespaceCommands {
    /// Write an editable JSON mapping for workflows, pipelines, function packages, and settings.
    Plan {
        /// Write the mapping to this file; omit to print it.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Apply an edited mapping after verifying that all workflow and pipeline runs have drained.
    Apply { file: PathBuf },
}
