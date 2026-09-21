use super::*;

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Start the supervisor daemon.
    Start {
        /// Run in the foreground instead of daemon mode.
        #[arg(long, default_value_t = false)]
        foreground: bool,
    },
    /// Stop the supervisor and all managed child processes.
    Stop,
    /// Stop and start the supervisor daemon.
    Restart {
        /// Run in the foreground instead of daemon mode after stopping.
        #[arg(long, default_value_t = false)]
        foreground: bool,
    },
    /// Show managed process state.
    Status {
        /// Open the live dashboard (or continuously refresh plain output when piped).
        #[arg(long, default_value_t = false)]
        watch: bool,
    },
    /// Show tails of managed process logs.
    Logs {
        /// Exact component name to show. Defaults to all components.
        #[arg(short, long)]
        component: Option<String>,
        /// Number of lines to show per component.
        #[arg(short, long, default_value_t = 80)]
        lines: usize,
        /// Refresh continuously.
        #[arg(short, long, default_value_t = false)]
        watch: bool,
    },
    /// Add, start, stop, or remove a dynamic process in the running supervisor.
    Process {
        #[command(subcommand)]
        command: ProcessCommands,
    },
    #[command(hide = true)]
    Supervise {
        #[arg(long, default_value_t = false)]
        foreground: bool,
    },
}
