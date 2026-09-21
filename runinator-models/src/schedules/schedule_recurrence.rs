use super::*;

/// Supported recurrence languages. `Weekdays` is the ergonomic form for the most common weekly
/// rule; `Rrule` accepts an RFC 5545 RRULE body and keeps DTSTART separate for safer editing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleRecurrence {
    Once {
        at: DateTime<Utc>,
    },
    Cron {
        expression: String,
    },
    Weekdays {
        days: Vec<ScheduleWeekday>,
        hour: u8,
        minute: u8,
        #[serde(default)]
        second: u8,
    },
    Rrule {
        /// RFC 5545 rule body, for example `FREQ=WEEKLY;BYDAY=TU,WE`.
        rule: String,
        /// The first occurrence and its local wall-clock time after conversion to `timezone`.
        dtstart: DateTime<Utc>,
    },
}
