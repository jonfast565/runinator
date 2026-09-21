use super::*;

#[derive(Debug, Subcommand)]
pub enum TerminalCommands {
    /// Send UTF-8 input to an active terminal.
    Input { effect: Uuid, data: String },
    /// Resize an active terminal.
    Resize { effect: Uuid, cols: u16, rows: u16 },
    /// Close terminal input.
    Close { effect: Uuid },
}
