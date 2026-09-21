use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "runinator-supervisor",
    about = "Lightweight local process supervisor for Runinator services"
)]
pub struct Cli {
    #[arg(
        short,
        long,
        global = true,
        default_value = "runinator-supervisor.json"
    )]
    pub config: PathBuf,

    #[command(subcommand)]
    pub command: Commands,
}

mod commands;
pub use self::commands::Commands;

mod process_commands;
pub use self::process_commands::ProcessCommands;
