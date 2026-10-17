use super::*;
use crate::artifacts::{ArtifactKind, ArtifactPath, ArtifactRef, RevisionSelector};

mod workflow_retry_class;
pub use self::workflow_retry_class::WorkflowRetryClass;

fn default_max_attempts() -> i64 {
    1
}

fn default_backoff_base_seconds() -> i64 {
    1
}

fn default_backoff_max_seconds() -> i64 {
    300
}

mod workflow_subflow_type;
pub use self::workflow_subflow_type::WorkflowSubflowType;

mod workflow_node_id;
pub use workflow_node_id::WorkflowNodeId;

mod workflow_node_ref;
pub use workflow_node_ref::WorkflowNodeRef;

mod workflow_retry;
pub use workflow_retry::WorkflowRetry;

mod workflow_reentry;
pub use workflow_reentry::WorkflowReentry;

mod workflow_subflow;
pub use workflow_subflow::WorkflowSubflow;

mod workflow_transitions;
pub use workflow_transitions::WorkflowTransitions;

mod workflow_branch;
pub use workflow_branch::WorkflowBranch;

mod workflow_node;
pub use workflow_node::WorkflowNode;
