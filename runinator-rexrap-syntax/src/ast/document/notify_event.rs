/// the runtime condition a header `notify` policy fires on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyEvent {
    Failure,
    RetryExhausted,
    Sla,
    Parked,
}

impl NotifyEvent {
    /// the keyword this event renders as.
    pub fn keyword(self) -> &'static str {
        match self {
            NotifyEvent::Failure => "failure",
            NotifyEvent::RetryExhausted => "retry_exhausted",
            NotifyEvent::Sla => "sla",
            NotifyEvent::Parked => "parked",
        }
    }

    /// the runtime `NotificationEvent` name this lowers to.
    pub fn runtime_name(self) -> &'static str {
        match self {
            NotifyEvent::Failure => "run_failed",
            NotifyEvent::RetryExhausted => "node_retry_exhausted",
            NotifyEvent::Sla => "run_sla_breached",
            NotifyEvent::Parked => "run_parked",
        }
    }

    /// duration events are evaluated by a periodic scan and are meaningless without a threshold.
    pub fn requires_threshold(self) -> bool {
        matches!(self, NotifyEvent::Sla | NotifyEvent::Parked)
    }
}
