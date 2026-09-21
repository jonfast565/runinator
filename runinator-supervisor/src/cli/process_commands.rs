use super::*;

#[derive(Debug, Subcommand)]
pub enum ProcessCommands {
    /// Register (and start, unless --no-autostart) a new process.
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        command: String,
        /// A command-line argument; repeat for multiple.
        #[arg(long = "arg")]
        args: Vec<String>,
        /// An environment variable as KEY=VALUE; repeat for multiple.
        #[arg(long = "env")]
        env: Vec<String>,
        #[arg(long)]
        cwd: Option<String>,
        /// Do not start the process immediately after adding it.
        #[arg(long, default_value_t = false)]
        no_autostart: bool,
    },
    /// Start a registered process that is stopped.
    Start { name: String },
    /// Stop a running process without removing it.
    Stop { name: String },
    /// Stop and forget a process.
    Remove { name: String },
}
