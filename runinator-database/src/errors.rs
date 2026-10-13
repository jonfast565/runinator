use runinator_platform::errors::EngineErrors;
use runinator_platform::errors::ErrorDescriptor;

// numbered error dictionary for the database engine (RUNI5xx).

pub const ACTION_DISPATCH_INVALID_JSON: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI501",
    "database.action_dispatch.invalid_command_json",
    "Stored action dispatch command is invalid JSON",
);
pub const ORCHESTRATION_EVENT_INVALID_ID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI502",
    "database.orchestration_event.invalid_event_id",
    "Stored orchestration event id is invalid",
);
pub const READY_NODE_INVALID_SOURCE_EVENT_ID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI503",
    "database.ready_node.invalid_source_event_id",
    "Stored ready-node source event id is invalid",
);

pub const TRIGGER_MISSING_ID: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI504",
    "database.trigger.missing_id",
    "Workflow trigger row has no id",
);
pub const TRIGGER_NOT_FOUND: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI505",
    "database.trigger.not_found",
    "Workflow trigger not found",
);
pub const TRIGGER_NOT_CRON: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI506",
    "database.trigger.not_cron",
    "Workflow trigger has no cron schedule to replay",
);

// code packages.
pub const FUNCTION_ARTIFACT_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI507",
    "database.function.artifact_missing",
    "Function artifact not found",
);
/// deleting an artifact a published version still pins would make that version unrunnable.
pub const FUNCTION_ARTIFACT_IN_USE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI508",
    "database.function.artifact_in_use",
    "Function artifact is still referenced by a version",
);
pub const FUNCTION_VERSION_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI509",
    "database.function.version_missing",
    "Function version not found",
);
pub const FUNCTION_ALIAS_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI510",
    "database.function.alias_missing",
    "Function alias not found",
);
pub const FUNCTION_ADAPTER_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI511",
    "database.function.adapter_missing",
    "Function adapter workflow not found",
);
pub const WORKFLOW_VM_CORRUPT_STATE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI512",
    "database.workflow_vm.corrupt_state",
    "Stored workflow VM state is invalid or incompatible",
);

pub const HUMAN_PLATFORM_ROLE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI514",
    "database.auth.human_platform_role",
    "Human platform access must be admin or absent",
);
pub const RESERVED_PLATFORM_ORGANIZATION: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI515",
    "database.org.reserved_platform",
    "Platform is an implicit scope and cannot be an organization",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[
    ADAPTER_QUEUE_FULL,
    PRE_047_DATABASE_UNSUPPORTED,
    WORKFLOW_PUBLICATION_CONFLICT,
    HUMAN_PLATFORM_ROLE,
    RESERVED_PLATFORM_ORGANIZATION,
    ACTION_DISPATCH_INVALID_JSON,
    ORCHESTRATION_EVENT_INVALID_ID,
    READY_NODE_INVALID_SOURCE_EVENT_ID,
    TRIGGER_MISSING_ID,
    TRIGGER_NOT_FOUND,
    TRIGGER_NOT_CRON,
    FUNCTION_ARTIFACT_MISSING,
    FUNCTION_ARTIFACT_IN_USE,
    FUNCTION_VERSION_MISSING,
    FUNCTION_ALIAS_MISSING,
    FUNCTION_ADAPTER_MISSING,
    WORKFLOW_VM_CORRUPT_STATE,
    WORKFLOW_IDENTITY_REQUIRED,
    NOTIFICATION_POLICY_SCOPE_MISMATCH,
    PACKAGE_CUTOVER_INVALID_STATE,
    PACKAGE_CORRUPT_STATE,
];

pub const WORKFLOW_PUBLICATION_CONFLICT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI516",
    "database.workflow.publication_conflict",
    "Workflow changed during publication; reload and retry",
);

/// database engine error dictionary.
pub struct DatabaseErrors;

impl EngineErrors for DatabaseErrors {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}

pub const ADAPTER_QUEUE_FULL: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI517",
    "database.adapter.queue_full",
    "Adapter delivery journal is full",
);

pub const PRE_047_DATABASE_UNSUPPORTED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI518",
    "database.pre_047_unsupported",
    "Pre-0.47 database unsupported",
);

pub const WORKFLOW_IDENTITY_REQUIRED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI519",
    "database.workflow.identity_required",
    "Workflow stable key and namespace are required",
);

pub const NOTIFICATION_POLICY_SCOPE_MISMATCH: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI520",
    "database.notification_policy.scope_mismatch",
    "Managed notification replacement contains a policy outside its scope",
);

pub const PACKAGE_CUTOVER_INVALID_STATE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI521",
    "database.package.cutover_invalid_state",
    "Stored executable state cannot be upgraded to code packages",
);

pub const PACKAGE_CORRUPT_STATE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI522",
    "database.package.corrupt_state",
    "Stored code-package metadata is invalid",
);
