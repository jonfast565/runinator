use super::*;

/// what happens to cron slots that came due while nothing was firing them (engine downtime, a
/// freeze window, or a `queue` policy holding the schedule back).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CatchupPolicy {
    /// collapse the whole backlog into a single run, then re-anchor to the next future slot. the
    /// historical behavior, and the default.
    #[default]
    FireOnce,
    /// replay every missed slot as its own run, up to [`TriggerCatchup::max_slots`].
    FireAll,
    /// abandon slots that came due more than [`TriggerCatchup::grace_seconds`] ago and re-anchor.
    Skip,
}

impl CatchupPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            CatchupPolicy::FireOnce => "fire_once",
            CatchupPolicy::FireAll => "fire_all",
            CatchupPolicy::Skip => "skip",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw {
            "fire_once" => Some(CatchupPolicy::FireOnce),
            "fire_all" => Some(CatchupPolicy::FireAll),
            "skip" => Some(CatchupPolicy::Skip),
            _ => None,
        }
    }
}
