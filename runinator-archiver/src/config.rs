use std::path::PathBuf;

use clap::Parser;
use runinator_db_cli::DatabaseBackend;
use runinator_platform::errors::SendableError;

mod cli;
pub use cli::Cli;

mod config;
pub use config::Config;
