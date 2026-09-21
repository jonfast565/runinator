use super::*;

#[derive(Debug, Subcommand)]
pub enum OrchestrationCommands {
    /// List orchestration instances.
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        pipeline_id: Option<Uuid>,
        #[arg(long)]
        adapter_id: Option<Uuid>,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        correlation: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
    /// Show one orchestration instance.
    Show { id: Uuid },
    /// Show normalized-event reduction history for an instance.
    Timeline { id: Uuid },
    /// Show durable orchestration epochs.
    Epochs { id: Uuid },
    /// Show durable commands issued to an orchestration.
    Commands { id: Uuid },
    /// Show evidence captured by an orchestration.
    Evidence { id: Uuid },
    /// Show workspace leases held by an orchestration.
    Workspaces { id: Uuid },
    /// Inspect and resolve external operations.
    Operations {
        #[command(subcommand)]
        command: OrchestrationOperationCommands,
    },
    /// Inspect or control pipeline orchestration debugging.
    Debug {
        #[command(subcommand)]
        command: OrchestrationDebugCommands,
    },
    /// Refresh an instance until it reaches a terminal state.
    Watch {
        id: Uuid,
        #[arg(long, default_value_t = 2)]
        interval: u64,
    },
    /// Submit an author-defined intent through the durable inbox.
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
    /// Create the next generation after a terminal orchestration outcome.
    Requeue {
        id: Uuid,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        idempotency_key: Option<String>,
    },
    /// List alternate correlation identities routed to an orchestration generation.
    Aliases { id: Uuid },
    /// Add an alternate correlation identity to an orchestration generation.
    AddAlias {
        id: Uuid,
        #[arg(long)]
        source: String,
        #[arg(long)]
        scope: String,
        #[arg(long)]
        correlation: String,
    },
    /// Remove an alternate correlation identity.
    RemoveAlias { id: Uuid, alias_id: Uuid },
    /// Configure and diagnose out-of-process event adapters.
    Adapters {
        #[command(subcommand)]
        command: OrchestrationAdapterCommands,
    },
}
