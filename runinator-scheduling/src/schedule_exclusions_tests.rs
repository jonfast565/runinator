use super::*;
use chrono::{Duration, TimeZone};
use runinator_models::schedules::ScheduleRecurrence;

fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}
fn daily() -> ScheduleSpec {
    ScheduleSpec {
        recurrence: ScheduleRecurrence::Cron {
            expression: "0 0 * * *".into(),
        },
        timezone: "UTC".into(),
        duration_seconds: 0,
    }
}

#[test]
fn blackout_is_half_open_and_skips_to_the_first_allowed_occurrence() {
    let policy = ScheduleExclusions {
        blackout_start: Some(start()),
        blackout_end: Some(start() + Duration::days(2)),
        ..Default::default()
    };
    assert!(!policy.contains(start() - Duration::seconds(1)).unwrap());
    assert!(policy.contains(start()).unwrap());
    assert!(!policy.contains(start() + Duration::days(2)).unwrap());
    assert_eq!(
        policy.next_after(&daily(), start()).unwrap(),
        start() + Duration::days(2)
    );
}

#[test]
fn recurrence_windows_and_blackouts_share_the_same_search() {
    let policy = ScheduleExclusions {
        schedules: vec![ScheduleSpec {
            recurrence: ScheduleRecurrence::Once {
                at: start() + Duration::days(1),
            },
            timezone: "UTC".into(),
            duration_seconds: 24 * 60 * 60,
        }],
        ..Default::default()
    };
    assert_eq!(
        policy.next_after(&daily(), start()).unwrap(),
        start() + Duration::days(2)
    );
}

#[test]
fn malformed_recurrences_preserve_typed_calendar_errors() {
    let policy = ScheduleExclusions {
        schedules: vec![ScheduleSpec {
            recurrence: ScheduleRecurrence::Cron {
                expression: "invalid".into(),
            },
            timezone: "UTC".into(),
            duration_seconds: 60,
        }],
        ..Default::default()
    };
    assert!(matches!(
        policy.next_after(&daily(), start()),
        Err(ScheduleError::Cron(_))
    ));
}

#[test]
fn pathological_exclusions_stop_at_the_search_budget() {
    let policy = ScheduleExclusions {
        blackout_start: Some(start()),
        blackout_end: Some(start() + Duration::days(10_001)),
        ..Default::default()
    };
    assert!(matches!(
        policy.next_after(&daily(), start()),
        Err(ScheduleError::ExclusionBudget)
    ));
}
