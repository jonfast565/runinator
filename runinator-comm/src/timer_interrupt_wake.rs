#[allow(unused_imports)]
use super::*;

/// A due occurrence of one configured workflow timer. The timer id names a frozen interrupt
/// declaration, so several independent periods can coexist on the same run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerInterruptWake {
    pub workflow_run_id: Uuid,
    pub timer_id: String,
    pub interval_seconds: i64,
}

impl TimerInterruptWake {
    pub(crate) fn dedupe_key(&self, due_at: DateTime<Utc>) -> String {
        format!(
            "timer-interrupt:{}:{}:{}",
            self.workflow_run_id,
            self.timer_id,
            due_at.timestamp()
        )
    }
}
