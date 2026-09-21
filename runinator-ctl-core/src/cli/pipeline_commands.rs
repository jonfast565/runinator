use super::*;

#[derive(Debug, Subcommand)]
pub enum PipelineCommands {
    /// List pipelines.
    List,
    /// Show a pipeline by UUID or canonical namespace.key, with its member workflows.
    Show { pipeline: String },
    /// Inspect or transfer pipeline ownership.
    Owner {
        #[command(subcommand)]
        command: PipelineOwnerCommands,
    },
    /// Manage pipeline triggers.
    Triggers {
        #[command(subcommand)]
        command: PipelineTriggerCommands,
    },
    /// Start a pipeline run.
    Run {
        /// Pipeline UUID or canonical namespace.key.
        pipeline: String,
        /// Run parameter as KEY=VALUE; repeat for several. Values parse as json when they can.
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        /// Read the run parameters from a json file instead.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
        /// Run this immutable pipeline revision instead of the current head.
        #[arg(long)]
        revision: Option<i64>,
        /// Start with this member as the sole initial frontier.
        #[arg(long = "from")]
        from: Option<String>,
        /// Wait for the run to reach a terminal status before returning.
        #[arg(long)]
        follow: bool,
    },
    /// Submit an auditable event to a pipeline's ingress policy. Use this for managed pipeline
    /// starts instead of bypassing the binding/reducer with a manual run.
    Ingress {
        /// Pipeline UUID or canonical namespace.key.
        pipeline: String,
        /// Admission correlation key. Reusing it follows the pipeline's active/terminal policy.
        #[arg(long)]
        correlation: String,
        /// Event source recorded in the immutable ingress ledger.
        #[arg(long, default_value = "runinatorctl")]
        source: String,
        /// Event type matched by the pipeline ingress policy.
        #[arg(long, default_value = "start")]
        event_type: String,
        /// Stable event identity for a safe retry. A UUID is generated when omitted.
        #[arg(long)]
        event_id: Option<String>,
        /// Event payload as KEY=VALUE; repeat for several. Values parse as JSON when they can.
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        /// Read the full event payload from a JSON file instead.
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
    },
    /// Inspect ingress admission for a scope and correlation key.
    IngressStatus { scope: String, correlation: String },
    /// Inspect the ingress admission event timeline.
    IngressTimeline { scope: String, correlation: String },
    /// List a pipeline's immutable revision history, newest first.
    Revisions {
        pipeline: String,
        #[arg(long, default_value_t = 20)]
        limit: i64,
    },
    /// Show one immutable pipeline revision and its digest.
    Revision { pipeline: String, revision: i64 },
    /// List pipeline runs, newest first.
    Runs {
        /// Only runs of one pipeline, by UUID or canonical namespace.key.
        #[arg(long)]
        pipeline: Option<String>,
        /// Only runs in this status, such as running, waiting, or failed.
        #[arg(long)]
        status: Option<String>,
        /// Only runs that have not reached a terminal status.
        #[arg(long)]
        open: bool,
    },
    /// Show a pipeline run and the member workflow runs it started.
    RunShow { run_id: Uuid },
    /// Show member attempts and graph progress for a pipeline run.
    RunTimeline {
        run_id: Uuid,
        /// Render a chronological table, an ASCII execution graph, or the complete JSON record.
        #[arg(long, value_enum, default_value_t = CliTimelineFormat::Table)]
        format: CliTimelineFormat,
    },
    /// Refresh a pipeline run timeline until it reaches a terminal status.
    RunWatch {
        run_id: Uuid,
        /// How often to refresh.
        #[arg(long, default_value_t = 2)]
        interval_seconds: u64,
        /// Render each refresh as a chronological table, an ASCII graph, or JSON.
        #[arg(long, value_enum, default_value_t = CliTimelineFormat::Table)]
        format: CliTimelineFormat,
    },
    /// Cancel a pipeline run.
    Cancel { run_id: Uuid },
    /// Permanently delete a pipeline run and its member workflow history.
    DeleteRun { run_id: Uuid },
    /// Pause a pipeline run.
    Pause { run_id: Uuid },
    /// Resume a paused pipeline run.
    Resume { run_id: Uuid },
    /// Resolve a pipeline run paused on an `inquire` member failure.
    Resolve {
        run_id: Uuid,
        /// Continue the pipeline or abort it.
        #[arg(long, value_enum, default_value_t = CliInquiryDecision::Continue)]
        decision: CliInquiryDecision,
        /// Who is deciding, recorded on the run.
        #[arg(long)]
        by: Option<String>,
        /// Note recorded with the decision.
        #[arg(long)]
        message: Option<String>,
    },
    /// Retry a failed or timed-out member that is still on the pipeline frontier.
    Retry {
        run_id: Uuid,
        member: String,
        #[arg(long = "param", value_name = "KEY=VALUE")]
        params: Vec<String>,
        #[arg(long = "json-file")]
        json_file: Option<PathBuf>,
    },
    /// Delete a pipeline. Its member workflows are untouched.
    Delete { pipeline: String },
    /// Allow a pipeline to admit manual, trigger, and ingress runs.
    Enable { pipeline: String },
    /// Block new manual, trigger, and ingress runs for a pipeline.
    Disable { pipeline: String },
}
