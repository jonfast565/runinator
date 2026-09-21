use super::*;

/// Why a step did not succeed. The graph distinguishes `on_failure`, `on_timeout`, and
/// `on_reject`, so a bare message is not enough to pick the edge a run should take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowFailureKind {
    #[default]
    Failed,
    TimedOut,
    Rejected,
    Canceled,
}
