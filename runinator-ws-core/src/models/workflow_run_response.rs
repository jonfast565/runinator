#[allow(unused_imports)]
use super::*;

#[derive(Debug, Serialize)]
pub struct WorkflowRunResponse {
    pub run: WorkflowRun,
    pub continuations: Vec<runinator_models::workflow_vm::WorkflowContinuation>,
    pub effects: Vec<runinator_models::workflow_vm::WorkflowEffect>,
    pub journal: Vec<runinator_models::workflow_vm::WorkflowJournalRecord>,
    pub cursors: Vec<runinator_models::workflow_vm::WorkflowVmCursor>,
    pub effect_output: Vec<runinator_models::workflow_vm::WorkflowEffectOutputEvent>,
}

impl WorkflowRunResponse {
    pub fn new(run: WorkflowRun) -> Self {
        Self {
            run,
            continuations: Vec::new(),
            effects: Vec::new(),
            journal: Vec::new(),
            cursors: Vec::new(),
            effect_output: Vec::new(),
        }
    }
}
