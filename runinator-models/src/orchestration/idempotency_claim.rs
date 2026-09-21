use super::*;

/// outcome of reserving an idempotency key for an action node, decided in one statement so
/// concurrent claimants cannot both acquire.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum IdempotencyClaim {
    /// the caller now owns the key and must execute, then record the outcome against it.
    Acquired,
    /// an execution already completed under this key; replay `result` instead of executing.
    Completed { result: Value },
    /// a different node run holds an unfinished reservation, so this delivery is a concurrent
    /// duplicate.
    Held { owner_effect_id: Uuid },
}
