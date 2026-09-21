use super::*;

#[derive(Debug, Subcommand)]
pub enum ArtifactCommands {
    /// List the artifacts a workflow effect produced.
    List {
        /// The effect whose artifacts to list.
        #[arg(long = "effect")]
        effect_id: Uuid,
    },
    /// Download one artifact output event.
    Download {
        #[arg(long)]
        effect: Uuid,
        #[arg(long)]
        event: Uuid,
        #[arg(short, long)]
        output: PathBuf,
    },
}
