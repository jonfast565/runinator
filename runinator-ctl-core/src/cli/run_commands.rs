use super::*;

#[derive(Debug, Subcommand)]
pub enum RunCommands {
    /// List recent or filtered workflow runs.
    List {
        /// Only runs in this status, such as running, waiting, or failed.
        #[arg(long)]
        status: Option<String>,
        /// Only runs of one workflow.
        #[arg(long = "workflow-id")]
        workflow_id: Option<Uuid>,
        /// Only runs that have not reached a terminal status.
        #[arg(long)]
        open: bool,
    },
    /// Show a workflow run and its VM execution records.
    Show { id: Uuid },
    /// Show AI token usage and cost for a run.
    Usage { id: Uuid },
    /// Show the author-facing execution timeline for a workflow run.
    Timeline {
        id: Uuid,
        /// Render a chronological table, an ASCII execution graph, or the complete JSON record.
        #[arg(long, value_enum, default_value_t = CliTimelineFormat::Table)]
        format: CliTimelineFormat,
    },
    /// Refresh a workflow run until interrupted or terminal.
    Watch {
        id: Uuid,
        /// How often to refresh.
        #[arg(long, default_value_t = 2)]
        interval_seconds: u64,
        /// Render each refresh as a chronological table, an ASCII graph, or JSON.
        #[arg(long, value_enum, default_value_t = CliTimelineFormat::Table)]
        format: CliTimelineFormat,
    },
    /// Print log chunks for a workflow effect.
    Logs { effect_id: Uuid },
    /// Advance one paused VM continuation by one boundary.
    Step {
        id: Uuid,
        #[arg(long)]
        cursor: Option<Uuid>,
    },
    /// Resume one paused VM continuation or all paused continuations.
    Continue {
        id: Uuid,
        #[arg(long)]
        cursor: Option<Uuid>,
    },
    /// Manage run-scoped debugger breakpoints.
    Breakpoints {
        #[command(subcommand)]
        command: BreakpointCommands,
    },
    /// Resume one continuation until it reaches a node or another breakpoint.
    ToNode {
        id: Uuid,
        cursor: Uuid,
        node_id: String,
    },
    /// Enable or disable pausing before a failure is routed.
    PauseOnFailure {
        id: Uuid,
        #[arg(action = clap::ArgAction::Set)]
        enabled: bool,
    },
    /// Deliver a named signal to a parked workflow run.
    Signal {
        id: Uuid,
        name: String,
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
    },
    /// Request an interrupt declared by the workflow.
    Interrupt {
        id: Uuid,
        source: String,
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
        #[arg(long)]
        continuation: Uuid,
    },
    /// Resolve an input-required effect with structured output.
    ResolveInput {
        effect: Uuid,
        #[arg(long = "json-file")]
        json_file: PathBuf,
        #[arg(long)]
        message: Option<String>,
    },
    /// Control an active provider terminal.
    Terminal {
        #[command(subcommand)]
        command: TerminalCommands,
    },
    /// Pause a workflow run.
    Pause { id: Uuid },
    /// Resume a workflow run.
    Resume { id: Uuid },
    /// Cancel a workflow run.
    Cancel { id: Uuid },
    /// Permanently delete a workflow run and its execution history.
    Delete { id: Uuid },
    /// Replay a workflow run.
    Replay {
        id: Uuid,
        /// Replay from this node id rather than from the start.
        #[arg(long = "from-step")]
        from_step_id: Option<String>,
        /// Acknowledge the freshly fetched safety plan before repeating external effects.
        #[arg(long)]
        acknowledge_review: bool,
    },
    /// Inspect a replay without creating a run or issuing provider work.
    ReplayPlan {
        id: Uuid,
        #[arg(long = "from-step")]
        from_step_id: Option<String>,
    },
    /// Rename a workflow run.
    Rename { id: Uuid, name: Option<String> },
    /// List the run-level artifacts a workflow run produced.
    Artifacts { id: Uuid },
}
