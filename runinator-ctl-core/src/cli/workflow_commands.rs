use super::*;

#[derive(Debug, Subcommand)]
pub enum WorkflowCommands {
    /// Create a ready-to-check REXRAP pack with a workflow, test fixture, and README.
    Scaffold {
        /// New pack directory. It must be absent or empty.
        path: PathBuf,
        /// Human-readable workflow and package name. Defaults from the directory name.
        #[arg(long)]
        name: Option<String>,
        /// REXRAP namespace for the starter workflow.
        #[arg(long, default_value = "local")]
        namespace: String,
    },
    /// List workflow definitions.
    List,
    /// Show a workflow by id or name.
    Show { workflow: String },
    /// Validate a workflow definition JSON file.
    Validate { file: PathBuf },
    /// Simulate a workflow definition on the server without publishing effects.
    Simulate {
        file: PathBuf,
        #[arg(long = "input-file")]
        input_file: Option<PathBuf>,
        #[arg(long = "replay-run")]
        replay_run: Option<Uuid>,
    },
    /// Preview downstream contract compatibility for a proposed workflow definition.
    ContractImpact { file: PathBuf },
    /// Import a workflow pack (an .rrx source or directory of .rrx sources), or save a workflow
    /// definition / import a workflow bundle from a JSON file. A source's `settings` blocks are
    /// imported with the pack to seed config/secret slots. When no path is given, falls back to the
    /// `~/.runinator/workflows` folder if it exists.
    Apply {
        file: Option<PathBuf>,
        /// Audited reason for overriding a breaking contract without a major bump (requires Own).
        #[arg(long)]
        contract_override_reason: Option<String>,
    },
    /// Import a compiled pack ZIP produced by a trusted build.
    ImportArchive {
        file: PathBuf,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        contract_override_reason: Option<String>,
    },
    /// Dry-run a workflow pack against `tests` blocks in .rrx sources: simulate the state machine offline with
    /// mocked task outputs and assert on the branch taken and final outputs. No server required.
    Test {
        /// Workflow pack source (.rrx or a directory of .rrx sources).
        file: PathBuf,
        /// Additional .rrx sources containing `tests` blocks. When omitted, pack sources are used.
        #[arg(long = "tests", value_name = "PATH")]
        tests: Vec<PathBuf>,
        /// Only run cases whose name contains this substring.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Apply a pack and run a live, billable evaluation corpus against real workflow providers.
    /// Every case is persisted as a named workflow run for later inspection.
    Eval {
        /// Workflow pack source (.rrx or a directory of .rrx sources).
        file: PathBuf,
        /// Directory containing JSON case fixtures, or one JSON suite file.
        #[arg(long)]
        corpus: PathBuf,
        /// Only run cases whose name contains this substring.
        #[arg(long)]
        filter: Option<String>,
        /// Maximum time to wait for each workflow or judge run.
        #[arg(long, default_value_t = 7200)]
        timeout_seconds: u64,
    },
    /// Watch a workflow pack, re-apply it on changes, and optionally run a workflow.
    Dev {
        file: Option<PathBuf>,
        /// Workflow id or name to run after each successful apply.
        #[arg(long)]
        run: Option<String>,
        /// Run parameter as KEY=VALUE; repeat for several. Values parse as json when they can.
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        /// Read the run parameters from a json file instead.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
        /// Start the run paused for the debugger.
        #[arg(long)]
        debug: bool,
        /// Name assigned to each created workflow run.
        #[arg(long)]
        name: Option<String>,
        /// How often to check source mtimes.
        #[arg(long, default_value_t = 500)]
        watch_interval_ms: u64,
        /// Quiet period after a change before compiling/importing.
        #[arg(long, default_value_t = 250)]
        debounce_ms: u64,
    },
    /// Export one workflow or the full workflow bundle.
    Export {
        workflow_id: Option<Uuid>,
        /// Write the bundle here instead of to stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// List a workflow's revision history, newest first.
    Revisions {
        /// Workflow id or name.
        workflow: String,
        /// Cap on revisions listed, newest first.
        #[arg(long, default_value_t = 20)]
        limit: i64,
    },
    /// Show one revision, including the definition it captured.
    Revision {
        /// Workflow id or name.
        workflow: String,
        /// Revision number, as listed by `workflows revisions`.
        revision: i64,
    },
    /// Restore an earlier revision as the workflow's current definition. The restore is saved as a
    /// new revision, so nothing is overwritten and the rollback itself stays in the history.
    Rollback {
        /// Workflow id or name.
        workflow: String,
        /// Revision number to restore.
        revision: i64,
    },
    /// Duplicate a workflow into a new version sharing its name (default bump: minor).
    Duplicate {
        /// Workflow id or name to duplicate.
        workflow: String,
        /// How much of the version to raise on the copy.
        #[arg(long, value_enum, default_value_t = CliBumpLevel::default())]
        bump: CliBumpLevel,
    },
    /// Allow a workflow to start new runs.
    Enable { workflow: String },
    /// Block a workflow from starting new runs.
    Disable { workflow: String },
    /// Permanently delete a workflow and its run history.
    Delete { workflow: String },
    /// Show AI token usage and cost for a workflow across runs.
    Usage {
        workflow: String,
        #[arg(long)]
        since: Option<DateTime<Utc>>,
        #[arg(long)]
        until: Option<DateTime<Utc>>,
    },
    /// Show cross-run transition statistics for one workflow node.
    Transitions { workflow: String, node: String },
    /// Create a workflow run.
    Run {
        workflow: String,
        /// Run parameter as KEY=VALUE; repeat for several. Values parse as json when they can.
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        /// Read the run parameters from a json file instead.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
        /// Start the run paused for the debugger.
        #[arg(long)]
        debug: bool,
        /// Name assigned to the created run.
        #[arg(long)]
        name: Option<String>,
    },
}
