use super::*;

#[derive(Debug, Subcommand)]
pub enum BillingCommands {
    /// Show the platform rate card.
    RateCard,
    /// Replace AI model rate entries from a JSON array.
    UpdateAi { file: PathBuf },
}
