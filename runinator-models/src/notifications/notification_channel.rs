use super::*;

/// where a fired policy delivers. `App` is persisted directly and `Provider` is dispatched through
/// the normal provider execution path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotificationChannel {
    #[default]
    App,
    Provider,
}

impl NotificationChannel {
    pub const ALL: [NotificationChannel; 2] =
        [NotificationChannel::App, NotificationChannel::Provider];

    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationChannel::App => "app",
            NotificationChannel::Provider => "provider",
        }
    }
}

impl TryFrom<&str> for NotificationChannel {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "app" => Ok(NotificationChannel::App),
            "provider" => Ok(NotificationChannel::Provider),
            other => Err(format!("unknown notification channel '{other}'")),
        }
    }
}
