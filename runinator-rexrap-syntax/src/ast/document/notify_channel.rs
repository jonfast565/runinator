/// where a header `notify` policy delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyChannel {
    App,
    Provider { provider: String, function: String },
}

impl NotifyChannel {
    pub fn keyword(&self) -> String {
        match self {
            NotifyChannel::App => "app".into(),
            NotifyChannel::Provider { provider, function } => format!("{provider}.{function}"),
        }
    }

    /// the runtime `NotificationChannel` name this lowers to.
    pub fn runtime_name(&self) -> &'static str {
        match self {
            NotifyChannel::App => "app",
            NotifyChannel::Provider { .. } => "provider",
        }
    }

    pub fn provider_binding(&self) -> Option<(&str, &str)> {
        match self {
            NotifyChannel::Provider { provider, function } => Some((provider, function)),
            _ => None,
        }
    }
}
