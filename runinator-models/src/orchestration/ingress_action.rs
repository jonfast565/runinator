use super::*;

/// The provider-neutral disposition selected by an ingress policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressAction {
    Start,
    Interrupt,
    Queue,
    Record,
    Requeue,
    Dispatch,
}

impl IngressAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Interrupt => "interrupt",
            Self::Queue => "queue",
            Self::Record => "record",
            Self::Requeue => "requeue",
            Self::Dispatch => "dispatch",
        }
    }

    pub fn is_allowed_when(self, lifecycle: IngressLifecycle) -> bool {
        matches!(
            (lifecycle, self),
            (IngressLifecycle::Unbound, Self::Start | Self::Record)
                | (
                    IngressLifecycle::Active,
                    Self::Interrupt | Self::Queue | Self::Record | Self::Dispatch
                )
                | (IngressLifecycle::Terminal, Self::Requeue | Self::Record)
        )
    }
}
