use super::*;

#[derive(Debug, Subcommand)]
pub enum PersonalKeyCommands {
    /// List assignable personal-key scopes.
    Scopes,
    /// List personal API keys without secrets.
    List,
    /// Create a personal API key from JSON and print its secret once.
    Create { file: PathBuf },
}
