/// what a firing does when the workflow is already at its concurrency cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConcurrencyPolicy {
    /// start the run anyway. the runtime default, and what an absent `concurrency` header means.
    Allow,
    /// drop the slot and move on.
    #[default]
    Skip,
    /// hold the slot due until capacity frees up, without creating anything.
    Queue,
    /// cancel the in-flight runs and start this one.
    CancelPrevious,
}

impl ConcurrencyPolicy {
    /// the keyword this policy renders as, which is also its runtime name.
    pub fn keyword(self) -> &'static str {
        match self {
            ConcurrencyPolicy::Allow => "allow",
            ConcurrencyPolicy::Skip => "skip",
            ConcurrencyPolicy::Queue => "queue",
            ConcurrencyPolicy::CancelPrevious => "cancel_previous",
        }
    }
}
