use super::*;

/// the root a value reference resolves against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowRefSource {
    Input,
    Prev,
    Workflow,
    Config,
    /// `interrupt.*` — what raised the interrupt this handler region is answering. only resolves
    /// inside a region; the root simply does not exist on an ordinary thread of control.
    Interrupt,
    // a compute-block local introduced by `let`, resolved from the `let` slot of the context.
    Local,
    NodeOutput(WorkflowNodeRef),
}
