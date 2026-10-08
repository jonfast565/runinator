#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationIntentWake {
    pub binding_id: Uuid,
    pub intent: String,
}

impl OrchestrationIntentWake {
    pub(crate) fn dedupe_key(&self, due_at: DateTime<Utc>) -> String {
        format!(
            "orchestration-intent:{}:{}:{}",
            self.binding_id,
            self.intent,
            due_at.timestamp_millis()
        )
    }
}
