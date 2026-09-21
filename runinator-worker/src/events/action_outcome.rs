/// terminal outcome of one action execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    Succeeded,
    Failed,
    TimedOut,
    Canceled,
}

impl ActionOutcome {
    /// stable lowercase label; shared with the worker metrics outcome dimension.
    pub fn as_str(self) -> &'static str {
        match self {
            ActionOutcome::Succeeded => "succeeded",
            ActionOutcome::Failed => "failed",
            ActionOutcome::TimedOut => "timed_out",
            ActionOutcome::Canceled => "canceled",
        }
    }
}
