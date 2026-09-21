use super::*;

/// what the trigger loop does when a workflow is already at its concurrency limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConcurrencyPolicy {
    /// start the run anyway; overlapping runs are the workflow's problem. the historical behavior.
    #[default]
    Allow,
    /// drop the slot: record the firing so it is never retried, and advance to the next one.
    Skip,
    /// leave the slot due and re-evaluate on the next tick, so it fires once capacity frees up.
    /// nothing is created while blocked, so a blocked schedule costs no runs and no wakes.
    Queue,
    /// cancel the workflow's in-flight runs, then start this one.
    CancelPrevious,
}

impl ConcurrencyPolicy {
    /// every policy, default first. the UI catalog reads this so the option list cannot drift from
    /// the variants the trigger loop actually honors.
    pub const ALL: [Self; 4] = [Self::Allow, Self::Skip, Self::Queue, Self::CancelPrevious];

    pub fn as_str(self) -> &'static str {
        match self {
            ConcurrencyPolicy::Allow => "allow",
            ConcurrencyPolicy::Skip => "skip",
            ConcurrencyPolicy::Queue => "queue",
            ConcurrencyPolicy::CancelPrevious => "cancel_previous",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw {
            "allow" => Some(ConcurrencyPolicy::Allow),
            "skip" => Some(ConcurrencyPolicy::Skip),
            "queue" => Some(ConcurrencyPolicy::Queue),
            "cancel_previous" => Some(ConcurrencyPolicy::CancelPrevious),
            _ => None,
        }
    }
}
