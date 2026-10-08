use runinator_platform::errors::EngineErrors;
use runinator_platform::errors::ErrorDescriptor;

// numbered error dictionary for the orchestration engine. these codes were previously owned by
// runinator-ws (RUNI1xx) and moved here with the repository/loop code that emits them; the numbers
// are kept stable so existing logs and dashboards keep resolving.

// pack import validation.
pub const IMPORT_UNKNOWN_SUBFLOW: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI120",
    "workflow.import.unknown_subflow",
    "Imported workflow references an unknown subflow",
);
pub const IMPORT_INVALID_TRIGGER_BLACKOUT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI121",
    "workflow.import.invalid_trigger_blackout",
    "Trigger blackout datetime is invalid",
);
pub const IMPORT_UNKNOWN_CHAINED_TARGET: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI122",
    "workflow.import.unknown_chained_target",
    "Imported workflow chains to an unknown target workflow",
);
pub const IMPORT_UNKNOWN_PIPELINE_MEMBER: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI123",
    "workflow.import.unknown_pipeline_member",
    "Imported pipeline references an unknown member workflow",
);
pub const IMPORT_AMBIGUOUS_ARTIFACT_REFERENCE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI124",
    "workflow.import.ambiguous_artifact_reference",
    "Imported workflow reference matches more than one artifact",
);
pub const ARTIFACT_HAS_INBOUND_REFERENCES: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI125",
    "workflow.artifact.has_inbound_references",
    "Artifact has inbound durable references",
);

// debug, control, and replay.
pub const DEBUG_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI130",
    "workflow.debug.not_found",
    "Workflow run not found",
);
pub const DEBUG_DISABLED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI131",
    "workflow.debug.disabled",
    "Workflow run is not a debug run",
);
pub const DEBUG_TERMINAL: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI132",
    "workflow.debug.terminal",
    "Workflow run is terminal",
);
pub const DEBUG_NO_ACTIVE_NODE: ErrorDescriptor =
    ErrorDescriptor::new("RUNI133", "workflow.debug.no_active_node", "No active node");
/// a debug verb named a thread of control the run does not hold.
pub const DEBUG_CURSOR_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI147",
    "workflow.debug.cursor_not_found",
    "Workflow run has no such cursor",
);

/// a speculative fork could not be created: no such parent, no such entry node, or the run already
/// carries as many "what if" branches as its state blob may hold.
pub const DEBUG_FORK_INVALID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI148",
    "workflow.debug.fork_invalid",
    "Cannot fork a speculative branch here",
);

/// an operation valid only on a speculative branch was aimed at a real thread of control.
pub const DEBUG_SPECULATIVE_ONLY: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI149",
    "workflow.debug.speculative_only",
    "Only a speculative cursor supports this operation",
);

pub const DEBUG_INVALID_PATCH: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI134",
    "workflow.debug.invalid_patch",
    "Invalid debug patch",
);
pub const PAUSE_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI135",
    "workflow.pause.not_found",
    "Workflow run not found",
);
pub const RESUME_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI136",
    "workflow.resume.not_found",
    "Workflow run not found",
);
pub const CANCEL_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI137",
    "workflow.cancel.not_found",
    "Workflow run not found",
);
pub const CONTROL_PUBLISH: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI138",
    "workflow.control.publish",
    "Failed to publish control command",
);
pub const EFFECT_RESULT_PUBLISH: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI139",
    "workflow.effect_result.publish",
    "Failed to publish effect result",
);
pub const PIPELINE_PAUSE_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI150",
    "pipeline.pause.not_found",
    "Pipeline run not found",
);
pub const PIPELINE_RESUME_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI151",
    "pipeline.resume.not_found",
    "Pipeline run not found",
);
pub const PIPELINE_NOT_FOUND: ErrorDescriptor =
    ErrorDescriptor::new("RUNI180", "pipeline.not_found", "Pipeline not found");
pub const PIPELINE_TRIGGER_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI181",
    "pipeline.trigger.not_found",
    "Pipeline trigger not found",
);
pub const PIPELINE_NO_ENTRY_MEMBERS: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI182",
    "pipeline.run.no_entry_members",
    "Pipeline has no entry members to start",
);
pub const PIPELINE_NO_PENDING_INQUIRY: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI183",
    "pipeline.run.no_pending_inquiry",
    "Pipeline run has no pending inquiry to resolve",
);
pub const PIPELINE_INQUIRY_MEMBER_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI184",
    "pipeline.run.inquiry_member_missing",
    "The pipeline member run behind the pending inquiry no longer exists",
);
pub const PIPELINE_CONCURRENCY_REJECTED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI185",
    "pipeline.run.concurrency_rejected",
    "Pipeline run rejected by its concurrency policy",
);
pub const PIPELINE_MEMBER_NOT_RETRYABLE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI186",
    "pipeline.run.member_not_retryable",
    "Pipeline member is not on the retry frontier",
);
pub const PIPELINE_DISABLED: ErrorDescriptor =
    ErrorDescriptor::new("RUNI187", "pipeline.run.disabled", "Pipeline is disabled");
pub const INGRESS_CONFIG_BINDING_INVALID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI190",
    "pipeline.ingress.config_binding_invalid",
    "Pipeline ingress config binding is invalid",
);
pub const REPLAY_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI139",
    "workflow.replay.not_found",
    "Workflow run not found",
);
pub const REPLAY_MISSING_STEP: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI140",
    "workflow.replay.missing_step",
    "Step not found in workflow snapshot",
);
pub const REPLAY_CONTROL_FLOW: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI141",
    "workflow.replay.control_flow",
    "Cannot replay through a control-flow ancestor",
);
pub const BACKGROUND_LOOP_EXITED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI177",
    "ws.background.loop_exited",
    "A background orchestration loop exited unexpectedly",
);
pub const MUTEX_MIGRATION_CONFLICT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI178",
    "workflow.mutex.migration_conflict",
    "Workflow mutex migration found conflicting live ownership",
);

// notification policy emission and delivery.
pub const NOTIFY_UNROUTABLE_CHANNEL: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI142",
    "notification.policy.unroutable_channel",
    "Notification policy targets a channel with no delivery provider",
);
pub const NOTIFY_MISSING_TARGET: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI143",
    "notification.policy.missing_target",
    "Notification policy has an external channel but no target",
);

pub const FREEZE_WINDOW_INVALID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI144",
    "schedule.freeze_window.invalid",
    "Freeze window is not a usable range",
);
pub const FREEZE_WINDOW_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI145",
    "schedule.freeze_window.not_found",
    "Freeze window not found",
);
pub const BACKFILL_INVALID_RANGE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI146",
    "schedule.backfill.invalid_range",
    "Backfill range is not replayable",
);

// artifact storage.
/// artifact bytes could not be written to the object store.
pub const ARTIFACT_STORE_FAILED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI150",
    "artifact.store_failed",
    "Could not store artifact bytes",
);
/// artifact bytes could not be read back. for a pre-blob row this usually means the upload landed on
/// a different replica's filesystem, which is exactly what the object store removes.
pub const ARTIFACT_UNREADABLE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI151",
    "artifact.unreadable",
    "Could not read artifact bytes",
);

// packaged functions.
/// an artifact digest was not a well-formed `sha256:<hex>`. checked before the digest is used to
/// build an object key, which is what keeps it from being a path.
pub const FUNCTION_INVALID_DIGEST: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI160",
    "function.invalid_digest",
    "Artifact digest is malformed",
);
/// uploaded bytes hashed to something other than the digest they were uploaded under. the whole
/// pinning story rests on the digest naming these exact bytes, so this is refused, not corrected.
pub const FUNCTION_DIGEST_MISMATCH: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI161",
    "function.digest_mismatch",
    "Artifact bytes do not match their digest",
);
/// a publish named an artifact that has not been uploaded.
pub const FUNCTION_ARTIFACT_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI162",
    "function.artifact_missing",
    "Artifact has not been uploaded",
);
/// artifact bytes could not be written to or read from the object store.
pub const FUNCTION_ARTIFACT_STORAGE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI163",
    "function.artifact_storage",
    "Could not store or read artifact bytes",
);
/// a package, version, export, or alias was not found.
pub const FUNCTION_NOT_FOUND: ErrorDescriptor =
    ErrorDescriptor::new("RUNI164", "function.not_found", "Function not found");

// the rexrap console.
/// a console session was not found.
pub const CONSOLE_SESSION_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI170",
    "console.session_not_found",
    "Console session not found",
);
/// a console cell was not found.
pub const CONSOLE_CELL_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI171",
    "console.cell_not_found",
    "Console cell not found",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[
    PROFILE_TRANSITION_FAILED,
    ADAPTER_EVENT_REJECTED,
    ADAPTER_EVENT_UNAVAILABLE,
    CONTRACT_PUBLICATION,
    REPLAY_UNSAFE,
    INTERACTION_REJECTED,
    IMPORT_UNKNOWN_SUBFLOW,
    IMPORT_INVALID_TRIGGER_BLACKOUT,
    IMPORT_UNKNOWN_CHAINED_TARGET,
    IMPORT_UNKNOWN_PIPELINE_MEMBER,
    IMPORT_AMBIGUOUS_ARTIFACT_REFERENCE,
    ARTIFACT_HAS_INBOUND_REFERENCES,
    DEBUG_NOT_FOUND,
    DEBUG_DISABLED,
    DEBUG_TERMINAL,
    DEBUG_NO_ACTIVE_NODE,
    DEBUG_CURSOR_NOT_FOUND,
    DEBUG_FORK_INVALID,
    DEBUG_SPECULATIVE_ONLY,
    DEBUG_INVALID_PATCH,
    PAUSE_NOT_FOUND,
    RESUME_NOT_FOUND,
    CANCEL_NOT_FOUND,
    CONTROL_PUBLISH,
    EFFECT_RESULT_PUBLISH,
    PIPELINE_PAUSE_NOT_FOUND,
    PIPELINE_RESUME_NOT_FOUND,
    PIPELINE_NOT_FOUND,
    PIPELINE_TRIGGER_NOT_FOUND,
    PIPELINE_NO_ENTRY_MEMBERS,
    PIPELINE_NO_PENDING_INQUIRY,
    PIPELINE_INQUIRY_MEMBER_MISSING,
    PIPELINE_CONCURRENCY_REJECTED,
    PIPELINE_MEMBER_NOT_RETRYABLE,
    PIPELINE_DISABLED,
    INGRESS_CONFIG_BINDING_INVALID,
    REPLAY_NOT_FOUND,
    REPLAY_MISSING_STEP,
    REPLAY_CONTROL_FLOW,
    NOTIFY_UNROUTABLE_CHANNEL,
    NOTIFY_MISSING_TARGET,
    FREEZE_WINDOW_INVALID,
    FREEZE_WINDOW_NOT_FOUND,
    BACKFILL_INVALID_RANGE,
    BACKGROUND_LOOP_EXITED,
    MUTEX_MIGRATION_CONFLICT,
    ARTIFACT_STORE_FAILED,
    ARTIFACT_UNREADABLE,
    FUNCTION_INVALID_DIGEST,
    FUNCTION_DIGEST_MISMATCH,
    FUNCTION_ARTIFACT_MISSING,
    FUNCTION_ARTIFACT_STORAGE,
    FUNCTION_NOT_FOUND,
    CONSOLE_SESSION_NOT_FOUND,
    CONSOLE_CELL_NOT_FOUND,
];

pub const CONTRACT_PUBLICATION: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI172",
    "workflow.contract.publication",
    "Workflow contract publication refused",
);
pub const REPLAY_UNSAFE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI173",
    "workflow.replay.unsafe",
    "Replay safety check refused execution",
);
pub const INTERACTION_REJECTED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI174",
    "notification.interaction.rejected",
    "Notification interaction rejected",
);

/// orchestration engine error dictionary.
pub struct EngineErrorCatalog;

impl EngineErrors for EngineErrorCatalog {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}

pub const ADAPTER_EVENT_REJECTED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI188",
    "adapter.event.rejected",
    "Adapter event rejected",
);
pub const ADAPTER_EVENT_UNAVAILABLE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI189",
    "adapter.event.unavailable",
    "Adapter event processing unavailable",
);

pub const PROFILE_TRANSITION_FAILED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI190",
    "profile.transition.failed",
    "Profile transition failed",
);
