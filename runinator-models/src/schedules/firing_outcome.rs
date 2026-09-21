use super::*;

/// why a due slot produced no run. recorded on the firing row so a missing run is explainable
/// after the fact instead of looking like a lost schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiringOutcome {
    /// a run was created for the slot.
    Fired,
    /// the concurrency policy declined the slot.
    ConcurrencySkipped,
    /// the catch-up policy abandoned the slot as too far past.
    CatchupSkipped,
    /// A recurring or one-shot blackout excluded the scheduled occurrence.
    ScheduleExcluded,
}

impl FiringOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            FiringOutcome::Fired => "fired",
            FiringOutcome::ConcurrencySkipped => "concurrency_skipped",
            FiringOutcome::CatchupSkipped => "catchup_skipped",
            FiringOutcome::ScheduleExcluded => "schedule_excluded",
        }
    }
}
