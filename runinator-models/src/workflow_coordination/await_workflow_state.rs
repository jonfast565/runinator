#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AwaitWorkflowState {
    pub workflow_id: Uuid,
    pub workflow_name: String,
    /// When awaiting a RexRap task handle, join exactly this child run.
    pub exact_run_id: Option<Uuid>,
    /// When awaiting a provider task handle, join exactly this independent task run.
    pub exact_task_run_id: Option<Uuid>,
    pub correlation_value: Option<String>,
    pub since_unix: Option<i64>,
    pub mode: String,
    pub deadline_unix: Option<i64>,
}
