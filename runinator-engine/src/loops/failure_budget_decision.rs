use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FailureBudgetDecision {
    Retry,
    Exhausted {
        outcome: BudgetExhaustion,
        handoff: Option<String>,
    },
}
