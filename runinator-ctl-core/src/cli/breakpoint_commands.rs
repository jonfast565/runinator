use super::*;

#[derive(Debug, Subcommand)]
pub enum BreakpointCommands {
    /// Replace the run's breakpoint set.
    Set {
        id: Uuid,
        #[arg(long = "breakpoint", required = true)]
        breakpoints: Vec<String>,
    },
    /// Remove every breakpoint from the run.
    Clear { id: Uuid },
}
