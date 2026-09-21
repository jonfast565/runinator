use super::*;

#[derive(Debug, Subcommand)]
pub enum NotebookCommands {
    /// Manage durable console sessions.
    Sessions {
        #[command(subcommand)]
        command: NotebookSessionCommands,
    },
    /// Manage durable console cells.
    Cells {
        #[command(subcommand)]
        command: NotebookCellCommands,
    },
}
