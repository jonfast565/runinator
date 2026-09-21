use super::*;

#[derive(Debug, Subcommand)]
pub enum MissionCommands {
    /// Start any mission recipe through its managed pipeline ingress policy.
    Start {
        /// Mission pipeline UUID or canonical namespace.key.
        pipeline: String,
        /// Stable mission identity. It is the correlation key for lifecycle and recovery events.
        #[arg(long)]
        correlation: String,
        /// Full mission input object. Its fields become the initial pipeline parameters.
        #[arg(long = "json-file")]
        json_file: PathBuf,
        /// Optional idempotent ingress event identity; generated when omitted.
        #[arg(long)]
        event_id: Option<String>,
    },
    /// List mission bindings. A mission is an orchestration whose ingress scope starts with `mission.`.
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
    /// Show a mission binding and its frozen policy.
    Show { id: Uuid },
    /// Show durable evidence produced across mission epochs.
    Evidence { id: Uuid },
    /// Send a bounded steering message to this mission's current steerable AI phase.
    Steer { id: Uuid, message: String },
    /// Submit a mission-specific, policy-authored lifecycle intent with an auditable reason.
    Intent {
        id: Uuid,
        name: String,
        #[arg(long)]
        reason: String,
        #[arg(long = "payload")]
        payload: Option<PathBuf>,
        #[arg(long)]
        idempotency_key: Option<String>,
    },
}
