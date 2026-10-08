use crate::{Result, ScheduleError, is_excluded, next_after};
use chrono::{DateTime, Utc};
use runinator_models::schedules::ScheduleSpec;

/// Parsed exclusion policy shared by workflow and pipeline trigger scheduling.
#[derive(Debug, Clone, Default)]
pub struct ScheduleExclusions {
    pub blackout_start: Option<DateTime<Utc>>,
    pub blackout_end: Option<DateTime<Utc>>,
    pub schedules: Vec<ScheduleSpec>,
}

impl ScheduleExclusions {
    pub fn contains(&self, slot: DateTime<Utc>) -> Result<bool> {
        if let (Some(start), Some(end)) = (self.blackout_start, self.blackout_end)
            && slot >= start
            && slot < end
        {
            return Ok(true);
        }
        for schedule in &self.schedules {
            if is_excluded(schedule, slot)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn next_after(
        &self,
        schedule: &ScheduleSpec,
        after: DateTime<Utc>,
    ) -> Result<DateTime<Utc>> {
        let mut cursor = after;
        for _ in 0..10_000 {
            let next = next_after(schedule, cursor)?;
            if !self.contains(next)? {
                return Ok(next);
            }
            cursor = next;
        }
        Err(ScheduleError::ExclusionBudget)
    }
}

#[cfg(test)]
#[path = "schedule_exclusions_tests.rs"]
mod tests;
