/// what the repl loop should do after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// keep editing.
    Pending,
    /// the line is finished; run it.
    Submit(String),
    /// leave the console.
    Exit,
    /// clear the scrollback.
    ClearScreen,
}
