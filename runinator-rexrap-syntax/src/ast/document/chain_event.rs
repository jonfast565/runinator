/// which terminal state of the source workflow fires a chained trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainEvent {
    Success,
    Failure,
    Complete,
}

impl ChainEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            ChainEvent::Success => "success",
            ChainEvent::Failure => "failure",
            ChainEvent::Complete => "complete",
        }
    }

    /// the `on_<event> workflow` keyword this event renders as.
    pub fn keyword(self) -> &'static str {
        match self {
            ChainEvent::Success => "on_success",
            ChainEvent::Failure => "on_failure",
            ChainEvent::Complete => "on_complete",
        }
    }
}
