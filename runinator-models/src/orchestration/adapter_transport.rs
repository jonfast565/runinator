use super::*;

/// How an orchestration adapter obtains external events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AdapterTransport {
    #[default]
    Webhook,
    Polling,
}

impl AdapterTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webhook => "webhook",
            Self::Polling => "polling",
        }
    }
}
