use super::*;

#[derive(Debug, Subcommand)]
pub enum DeadLetterCommands {
    /// List dead letters.
    List {
        #[arg(long)]
        channel: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
}
