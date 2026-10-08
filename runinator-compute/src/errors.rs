use runinator_platform::errors::EngineErrors;
use runinator_platform::errors::ErrorDescriptor;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct WorkflowTypeDiagnostic {
    pub path: String,
    pub expected: String,
    pub actual: String,
    pub message: String,
}

mod workflow_validation_error;
pub use self::workflow_validation_error::WorkflowValidationError;

// numbered error dictionary for the workflow validator.
pub const MISSING_NODES: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW001",
    "workflow.missing_nodes",
    "definition.nodes must be an array",
);
pub const MISSING_START: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW002",
    "workflow.missing_start",
    "definition.start must name the first node",
);
pub const DUPLICATE_NODE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW003",
    "workflow.duplicate_node",
    "Node is duplicated",
);
pub const MISSING_START_NODE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW004",
    "workflow.missing_start_node",
    "Start node does not exist",
);
pub const MISSING_START_KIND: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW005",
    "workflow.missing_start_kind",
    "definition.start must reference a start node",
);
pub const MISSING_END_NODE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW006",
    "workflow.missing_end_node",
    "Workflow must include an end node",
);
pub const MISSING_TRANSITION: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW007",
    "workflow.missing_transition",
    "Node references a missing node",
);
pub const INVALID_NODE: ErrorDescriptor =
    ErrorDescriptor::new("WORKFLOW008", "workflow.invalid_node", "Node is invalid");
pub const MISSING_ACTION: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW009",
    "workflow.missing_action",
    "Action node requires action configuration",
);
pub const INVALID_RETRY: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW010",
    "workflow.invalid_retry",
    "retry.max_attempts must be greater than zero",
);
pub const INVALID_TIMEOUT: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW011",
    "workflow.invalid_timeout",
    "timeout_seconds must be greater than zero",
);
pub const INVALID_LOOP_LIMIT: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW012",
    "workflow.invalid_loop_limit",
    "max_iterations must be greater than zero",
);
pub const MISSING_SUBFLOW_TARGET: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW013",
    "workflow.missing_subflow_target",
    "Subflow requires subflow.target",
);
pub const INVALID_REENTRY: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW014",
    "workflow.invalid_reentry",
    "reentry.max_visits must be greater than zero when reentry is enabled",
);
pub const REF_CYCLE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW015",
    "workflow.ref_cycle",
    "Unsupported local $ref cycle",
);
pub const MISSING_REF: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW016",
    "workflow.missing_ref",
    "$ref could not be resolved",
);
pub const INVALID_VALUE_REF: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW017",
    "workflow.invalid_value_ref",
    "Runtime value reference is invalid",
);
pub const INVALID_CONDITION: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW018",
    "workflow.invalid_condition",
    "Declarative condition is invalid",
);
pub const INVALID_NODE_PARAMETERS: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW019",
    "workflow.invalid_node_parameters",
    "Node parameters are invalid",
);
pub const INVALID_SUBFLOW_ID: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW020",
    "workflow.invalid_subflow_target",
    "References a non-existent workflow id",
);
pub const TYPE_ERROR: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW021",
    "workflow.type_error",
    "Type validation failed",
);
pub const TYPE_DIAGNOSTIC: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW022",
    "workflow.type_diagnostic",
    "Type validation failed",
);
pub const MAP_CONCURRENCY_BODY_NOT_ISOLATABLE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW023",
    "workflow.map_concurrency_body_not_isolatable",
    "Map node with concurrency > 1 requires an isolatable body",
);
pub const INVALID_COMPUTE_PROGRAM: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW024",
    "workflow.invalid_compute_program",
    "Compute program is invalid",
);
pub const UNKNOWN_INTRINSIC: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW025",
    "workflow.unknown_intrinsic",
    "Unknown intrinsic",
);
pub const INTRINSIC_ERROR: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW026",
    "workflow.intrinsic_error",
    "Intrinsic failed",
);
pub const INVALID_GOTO_TARGET: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW027",
    "workflow.invalid_goto_target",
    "Compute goto target is invalid",
);
pub const INVALID_NODE_REFERENCE_TYPE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW028",
    "workflow.invalid_node_reference_type",
    "Node reference targets an invalid node kind",
);
pub const MUTEX_RELEASE_BEFORE_ACQUIRE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW029",
    "workflow.mutex_release_before_acquire",
    "Mutex release can be reached before the lock is acquired",
);

pub const INTERRUPT_HANDLER_NOT_ISOLATABLE: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW030",
    "workflow.interrupt_handler_not_isolatable",
    "Interrupt handler region is not single-entry/single-exit",
);
pub const INVALID_INGRESS_POLICY: ErrorDescriptor = ErrorDescriptor::new(
    "WORKFLOW031",
    "workflow.invalid_ingress_policy",
    "Ingress policy is invalid for a workflow",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[
    MISSING_NODES,
    MISSING_START,
    DUPLICATE_NODE,
    MISSING_START_NODE,
    MISSING_START_KIND,
    MISSING_END_NODE,
    MISSING_TRANSITION,
    INVALID_NODE,
    MISSING_ACTION,
    INVALID_RETRY,
    INVALID_TIMEOUT,
    INVALID_LOOP_LIMIT,
    MISSING_SUBFLOW_TARGET,
    INVALID_REENTRY,
    REF_CYCLE,
    MISSING_REF,
    INVALID_VALUE_REF,
    INVALID_CONDITION,
    INVALID_NODE_PARAMETERS,
    INVALID_SUBFLOW_ID,
    TYPE_ERROR,
    TYPE_DIAGNOSTIC,
    MAP_CONCURRENCY_BODY_NOT_ISOLATABLE,
    INVALID_COMPUTE_PROGRAM,
    UNKNOWN_INTRINSIC,
    INTRINSIC_ERROR,
    INVALID_GOTO_TARGET,
    INVALID_NODE_REFERENCE_TYPE,
    MUTEX_RELEASE_BEFORE_ACQUIRE,
    INTERRUPT_HANDLER_NOT_ISOLATABLE,
    INVALID_INGRESS_POLICY,
];
