#[allow(unused_imports)]
use super::*;

/// Ingress message queued for web-service consumption (drive / control request).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngressMessage {
    pub command: WsIngressCommand,
    #[serde(default)]
    pub dedupe_key: Option<String>,
    pub enqueued_at: DateTime<Utc>,
}

impl IngressMessage {
    /// Stamp an outgoing observation with its command-owned deduplication identity.
    pub fn deduplicated(command: WsIngressCommand) -> Self {
        Self {
            dedupe_key: Some(command.dedupe_key()),
            command,
            enqueued_at: Utc::now(),
        }
    }

    pub fn dedupe_key_or_hash(&self) -> String {
        self.dedupe_key
            .clone()
            .unwrap_or_else(|| self.command.dedupe_key())
    }
}
