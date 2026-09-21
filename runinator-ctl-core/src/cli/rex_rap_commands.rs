use super::*;

#[derive(Debug, Subcommand)]
pub enum RexRapCommands {
    /// Compile a workflow block from an .rrx source into a workflow definition JSON.
    Compile {
        file: PathBuf,
        /// Write the JSON here instead of to stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// REXRAP type checking policy. Use permissive only for legacy investigation.
        #[arg(long, value_enum, default_value_t = CliTyping::Strict)]
        typing: CliTyping,
    },
    /// Decompile a workflow definition JSON file back into .rrx source.
    Decompile {
        file: PathBuf,
        /// Write the .rrx source here instead of to stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Emit the canonical fully-explicit form: start edge, ids and arrows on every node,
        /// and all defaulted values (timeout/retry/limit/concurrency/approval type).
        #[arg(long)]
        explicit: bool,
    },
    /// Format an .rrx source.
    Format {
        file: PathBuf,
        /// Write the formatted source here instead of over the file.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Report whether the file is already formatted, changing nothing.
        #[arg(long)]
        check: bool,
    },
    /// Parse, lower, and validate an .rrx source, printing any diagnostics.
    Check {
        file: PathBuf,
        /// REXRAP type checking policy. Use permissive only for legacy investigation.
        #[arg(long, value_enum, default_value_t = CliTyping::Strict)]
        typing: CliTyping,
    },
}
