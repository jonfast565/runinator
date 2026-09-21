use super::*;

#[derive(Debug, Subcommand)]
pub enum TriggerCommands {
    /// List triggers for a workflow by id or name.
    List { workflow: String },
    /// Show one trigger by id.
    Show { trigger_id: Uuid },
    /// Create or replace a trigger from JSON.
    Apply { file: PathBuf },
    /// Delete a trigger.
    Delete { trigger_id: Uuid },
    /// List triggers due for execution.
    Due,
    /// Create a run from a trigger.
    Run {
        trigger_id: Uuid,
        /// Run parameter as KEY=VALUE; repeat for several.
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        /// Read the run parameters from a json file instead.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
        /// Start the run paused for the debugger.
        #[arg(long)]
        debug: bool,
    },
    /// Replay a cron trigger's slots across a past range. Slots already fired keep their original
    /// run, so an overlapping range is safe to re-issue.
    Backfill {
        trigger_id: Uuid,
        /// Start of the range, exclusive (RFC 3339, e.g. 2026-08-01T00:00:00Z).
        #[arg(long)]
        from: DateTime<Utc>,
        /// End of the range, inclusive (RFC 3339). Defaults to now.
        #[arg(long)]
        to: Option<DateTime<Utc>>,
        /// Cap on slots replayed.
        #[arg(long)]
        limit: Option<i64>,
        /// Report the slots that would fire without creating any runs.
        #[arg(long)]
        dry_run: bool,
    },
}
