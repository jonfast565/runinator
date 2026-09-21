use super::*;

/// The deterministic completion policy shared by joins and races.  It deliberately lives in the
/// VM record crate instead of the graph parser: persisted continuations must remain interpretable
/// after the authoring definition is no longer available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowBranchPolicy {
    #[default]
    All,
    Any,
    FirstSuccess,
}

impl WorkflowBranchPolicy {
    pub const fn first_success() -> Self {
        Self::FirstSuccess
    }
}
