use super::*;

#[derive(Debug, Subcommand)]
pub enum RecordCommands {
    /// List external-item records.
    ExternalItems,
    /// List automation-event records.
    Events,
}
