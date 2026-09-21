use super::*;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WorkflowValidationError {
    #[error("WORKFLOW001 - workflow definition.nodes must be an array")]
    MissingNodes,
    #[error("WORKFLOW002 - workflow definition.start must name the first node")]
    MissingStart,
    #[error("WORKFLOW003 - workflow node '{0}' is duplicated")]
    DuplicateNode(String),
    #[error("WORKFLOW004 - workflow start node '{0}' does not exist")]
    MissingStartNode(String),
    #[error("WORKFLOW005 - workflow definition.start must reference a start node")]
    MissingStartKind,
    #[error("WORKFLOW006 - workflow must include an end node")]
    MissingEndNode,
    #[error("WORKFLOW007 - workflow node '{node}' references missing node '{target}'")]
    MissingTransition { node: String, target: String },
    #[error("WORKFLOW008 - workflow node is invalid: {0}")]
    InvalidNode(String),
    #[error("WORKFLOW009 - workflow node '{0}' of kind action requires action configuration")]
    MissingAction(String),
    #[error("WORKFLOW010 - workflow node '{0}' retry.max_attempts must be greater than zero")]
    InvalidRetry(String),
    #[error("WORKFLOW011 - workflow node '{0}' timeout_seconds must be greater than zero")]
    InvalidTimeout(String),
    #[error("WORKFLOW012 - workflow node '{0}' max_iterations must be greater than zero")]
    InvalidLoopLimit(String),
    #[error("WORKFLOW013 - workflow node '{0}' of kind subflow requires subflow.target")]
    MissingSubflowTarget(String),
    #[error(
        "WORKFLOW014 - workflow node '{0}' reentry.max_visits must be greater than zero when reentry is enabled"
    )]
    InvalidReentry(String),
    #[error("WORKFLOW015 - workflow node '{0}' uses unsupported local $ref cycle")]
    RefCycle(String),
    #[error("WORKFLOW016 - workflow $ref '{0}' could not be resolved")]
    MissingRef(String),
    #[error("WORKFLOW017 - runtime value reference '{0}' is invalid")]
    InvalidValueRef(String),
    #[error("WORKFLOW018 - declarative condition is invalid: {0}")]
    InvalidCondition(String),
    #[error("WORKFLOW019 - workflow node '{node}' parameters are invalid: {message}")]
    InvalidNodeParameters { node: String, message: String },
    #[error("WORKFLOW020 - workflow node '{node}' references non-existent workflow with id {id}")]
    InvalidSubflowId { node: String, id: Uuid },
    #[error("WORKFLOW021 - workflow type validation failed: {0}")]
    TypeError(String),
    #[error("WORKFLOW022 - workflow type validation failed: {}", .0.message)]
    TypeDiagnostic(WorkflowTypeDiagnostic),
    #[error(
        "WORKFLOW023 - map node '{node}' with concurrency > 1 requires an isolatable body: {reason}"
    )]
    MapConcurrencyBodyNotIsolatable { node: String, reason: String },
    #[error("WORKFLOW024 - compute program is invalid: {0}")]
    InvalidComputeProgram(String),
    #[error("WORKFLOW025 - unknown intrinsic '{0}'")]
    UnknownIntrinsic(String),
    #[error("WORKFLOW026 - intrinsic '{name}' failed: {message}")]
    IntrinsicError { name: String, message: String },
    #[error("WORKFLOW027 - compute goto target '{0}' is invalid")]
    InvalidGotoTarget(String),
    #[error(
        "WORKFLOW028 - workflow node '{node}' {reference} references node '{target}' of kind {target_kind}, expected {expected}"
    )]
    InvalidNodeReferenceType {
        node: String,
        reference: String,
        target: String,
        target_kind: String,
        expected: String,
    },
    #[error(
        "WORKFLOW029 - mutex release node '{node}' for lock '{name}' can be reached before the lock is acquired"
    )]
    MutexReleaseBeforeAcquire { node: String, name: String },
    // note: the source field is named `on`, not `source` — thiserror reserves `source` for the
    // error cause and would try to treat a plain String as one.
    #[error(
        "WORKFLOW030 - interrupt handler '{handler}' for source '{on}' is not a valid region: {reason}"
    )]
    InterruptHandlerNotIsolatable {
        handler: String,
        on: String,
        reason: String,
    },
    #[error("WORKFLOW031 - workflow ingress policy is invalid: {0}")]
    InvalidIngressPolicy(String),
}

impl EngineErrors for WorkflowValidationError {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}

impl WorkflowValidationError {
    pub fn type_diagnostic(&self) -> Option<&WorkflowTypeDiagnostic> {
        match self {
            Self::TypeDiagnostic(diagnostic) => Some(diagnostic),
            _ => None,
        }
    }
}
