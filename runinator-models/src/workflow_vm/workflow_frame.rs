use super::*;

/// Durable state scoped to one continuation. Frames replace the graph reducer's cursor, node-run,
/// and invocation-call bookkeeping; every value needed to resume a branch is serializable here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkflowFrame {
    Loop(WorkflowLoopFrame),
    Reentry(WorkflowReentryFrame),
    Try(WorkflowTryFrame),
    Map(WorkflowMapFrame),
    Fork(WorkflowForkFrame),
    Join(WorkflowJoinFrame),
    Race(WorkflowRaceFrame),
    Interrupt(WorkflowInterruptFrame),
    Compensation(Box<WorkflowCompensationFrame>),
    Invocation(WorkflowInvocationFrame),
    Debug(WorkflowDebugFrame),
}
