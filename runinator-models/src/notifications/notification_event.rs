use super::*;

/// the runtime condition a [`NotificationPolicy`] fires on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum NotificationEvent {
    /// a workflow run reached a terminal failed/timed-out state.
    #[default]
    RunFailed,
    /// a node exhausted its retry policy without succeeding.
    NodeRetryExhausted,
    /// a run stayed open past its declared sla.
    RunSlaBreached,
    /// a run sat parked (waiting) past a threshold without progressing.
    RunParked,
    /// a settings-store secret entered its configured ahead-of-expiry warning window.
    SecretExpiring,
}

impl NotificationEvent {
    pub const ALL: [NotificationEvent; 5] = [
        NotificationEvent::RunFailed,
        NotificationEvent::NodeRetryExhausted,
        NotificationEvent::RunSlaBreached,
        NotificationEvent::RunParked,
        NotificationEvent::SecretExpiring,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationEvent::RunFailed => "run_failed",
            NotificationEvent::NodeRetryExhausted => "node_retry_exhausted",
            NotificationEvent::RunSlaBreached => "run_sla_breached",
            NotificationEvent::RunParked => "run_parked",
            NotificationEvent::SecretExpiring => "secret_expiring",
        }
    }

    /// duration-based events are evaluated by the periodic scanner rather than at a transition, and
    /// require a threshold to be meaningful.
    pub fn is_duration_based(&self) -> bool {
        matches!(
            self,
            NotificationEvent::RunSlaBreached | NotificationEvent::RunParked
        )
    }
}

impl TryFrom<&str> for NotificationEvent {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "run_failed" => Ok(NotificationEvent::RunFailed),
            "node_retry_exhausted" => Ok(NotificationEvent::NodeRetryExhausted),
            "run_sla_breached" => Ok(NotificationEvent::RunSlaBreached),
            "run_parked" => Ok(NotificationEvent::RunParked),
            "secret_expiring" => Ok(NotificationEvent::SecretExpiring),
            other => Err(format!("unknown notification event '{other}'")),
        }
    }
}
