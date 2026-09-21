#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRunDetail {
    pub run: WorkflowRun,
    #[serde(default)]
    pub continuations: Vec<WorkflowContinuation>,
    #[serde(default)]
    pub effects: Vec<WorkflowEffect>,
    #[serde(default)]
    pub journal: Vec<WorkflowJournalRecord>,
    #[serde(default)]
    pub cursors: Vec<WorkflowVmCursor>,
    #[serde(default)]
    pub effect_output: Vec<WorkflowEffectOutputEvent>,
    #[serde(default)]
    pub ai_usage: Option<Value>,
}
