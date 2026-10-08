use super::{
    InterruptSource, Label, Value, WorkflowBranchPolicy, WorkflowInstruction, WorkflowNodeKind,
};

/// An instruction before its graph targets have been laid out.
pub(super) enum PendingInstruction {
    Instruction(Box<WorkflowInstruction>),
    Jump(Label),
    Branch(
        Vec<(runinator_models::workflows::WorkflowCondition, Label)>,
        Option<Label>,
    ),
    Select(WorkflowNodeKind, Value, Vec<Label>, Option<Label>),
    Fork(Vec<Label>, String),
    BeginLoop {
        loop_key: String,
        body: Label,
        exit: Label,
        max_iterations: Option<u64>,
    },
    CheckInterrupt(Vec<(InterruptSource, Option<String>, Option<i64>, Label)>),
    BeginTry {
        try_key: String,
        catch: Option<Label>,
        on_timeout: Option<Label>,
        on_reject: Option<Label>,
        finally: Option<Label>,
    },
    Race {
        targets: Vec<Label>,
        race_key: String,
        winner: WorkflowBranchPolicy,
    },
    BeginMap {
        map_key: String,
        body: Label,
        exit: Label,
        concurrency: u64,
    },
    Reenter {
        reentry_key: String,
        target: Label,
        exhausted: Option<Label>,
        max_visits: u64,
    },
}

impl PendingInstruction {
    pub(super) fn instruction(instruction: WorkflowInstruction) -> Self {
        Self::Instruction(Box::new(instruction))
    }
}
