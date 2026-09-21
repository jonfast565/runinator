use super::*;

#[derive(Debug, Subcommand)]
pub enum OrchestrationAdapterCommands {
    /// List loaded adapter kinds and their typed metadata.
    Kinds,
    /// List adapter instances in the selected organization.
    List,
    /// Show fleet-wide adapter summaries.
    Summaries,
    /// Show adapter-host health.
    Health,
    /// Show an adapter and its immutable revisions.
    Show { id: Uuid },
    /// Show durable checkpoint, schedule, and health for a polling adapter.
    PollStatus { id: Uuid },
    /// List recent durable delivery post-mortems for an adapter.
    Deliveries { id: Uuid },
    /// Show one durable delivery post-mortem.
    Delivery { id: Uuid, delivery_id: Uuid },
    /// List recent durable polling attempts, including queued dry runs.
    Attempts { id: Uuid },
    /// Show the adapter's ingress inspection gate.
    Inspection { id: Uuid },
    /// Set the adapter ingress inspection mode.
    InspectionSet {
        id: Uuid,
        #[arg(value_enum)]
        mode: CliInspectionMode,
    },
    /// Approve, retry, or drop one held delivery.
    DeliveryDecide {
        id: Uuid,
        delivery_id: Uuid,
        #[arg(value_enum)]
        decision: CliDeliveryDecision,
    },
    /// Release deliveries held while an adapter was paused.
    Release { id: Uuid },
    /// Create or update an adapter from a JSON definition. Secret values must be stored Secret IDs.
    Apply {
        file: PathBuf,
        /// Existing adapter to update; omit to create a new instance.
        #[arg(long)]
        id: Option<Uuid>,
    },
    /// Validate an adapter draft without persisting it.
    Validate { file: PathBuf },
    /// Test a draft adapter against a captured request JSON document.
    TestDraft { file: PathBuf, request: PathBuf },
    /// Verify and normalize a sample request described by a JSON file.
    Test { id: Uuid, file: PathBuf },
    /// Delete an adapter that has never admitted a binding.
    Delete { id: Uuid },
    /// Resume webhook acceptance and polling for an adapter.
    Enable { id: Uuid },
    /// Pause webhook acceptance and polling for an adapter.
    Disable { id: Uuid },
    /// Reload filesystem-installed adapter plugins. Platform admin only.
    Reload,
}
