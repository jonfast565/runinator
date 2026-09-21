use super::*;

/// What a finished handler decided for the thread it suspended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkflowInterruptOutcome {
    /// Make the interrupted thread runnable again at this location.
    Resume { instruction_pointer: usize },
    /// Settle the interrupted node failed and let the main flow's own routing decide. A handler
    /// can never fail the run directly; this is the strongest thing it can say.
    Fail { message: String },
}
