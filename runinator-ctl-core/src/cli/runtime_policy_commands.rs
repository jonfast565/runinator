use super::*;

#[derive(Debug, Subcommand)]
pub enum RuntimePolicyCommands {
    Show { language: String },
    Apply { language: String, file: PathBuf },
    Delete { language: String },
}
