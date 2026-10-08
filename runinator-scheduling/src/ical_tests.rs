//! calendar serialization, exclusions, and recurrence expansion.

use super::*;
use chrono::TimeZone;

fn entry(recurrence: ScheduleRecurrence) -> CalendarEntry {
    CalendarEntry {
        uid: "schedule".into(),
        summary: "Meeting; planning, review".into(),
        description: "First\nSecond".into(),
        schedule: ScheduleSpec {
            recurrence,
            timezone: "America/New_York".into(),
            duration_seconds: 0,
        },
        exclusions: Vec::new(),
    }
}

#[test]
fn native_recurrence_and_exclusions_use_local_dates() {
    let start = Utc.with_ymd_and_hms(2026, 9, 1, 7, 0, 0).unwrap();
    let mut entry = entry(ScheduleRecurrence::Rrule {
        rule: "  RRULE:FREQ=DAILY;COUNT=2  ".into(),
        dtstart: start,
    });
    entry
        .exclusions
        .push(ScheduleSpec::once(start, start + Duration::minutes(1)));
    let calendar = render("Schedules", &[entry], start, 2).unwrap();
    assert!(calendar.contains("DTSTART;TZID=America/New_York:20260901T030000\r\n"));
    assert!(calendar.contains("EXDATE;TZID=America/New_York:20260901T030000\r\n"));
    assert!(calendar.contains("RRULE:FREQ=DAILY;COUNT=2\r\n"));
    assert!(calendar.contains("SUMMARY:Meeting\\; planning\\, review\r\n"));
    assert!(calendar.contains("DESCRIPTION:First\\nSecond\r\n"));
    assert!(calendar.contains("DURATION:PT0H1M0S\r\n"));
    assert!(calendar.ends_with("END:VCALENDAR\r\n"));
}

#[test]
fn once_dates_remain_utc_and_exclusions_short_circuit_errors() {
    let start = Utc.with_ymd_and_hms(2026, 9, 1, 7, 0, 0).unwrap();
    let mut entry = entry(ScheduleRecurrence::Once { at: start });
    let calendar = render("Schedules", &[entry.clone()], start, 1).unwrap();
    assert!(calendar.contains("DTSTART:20260901T070000Z\r\n"));
    entry
        .exclusions
        .push(ScheduleSpec::once(start, start + Duration::minutes(1)));
    let mut invalid = entry.schedule.clone();
    invalid.timezone = "invalid".into();
    invalid.duration_seconds = 60;
    entry.exclusions.push(invalid);
    let calendar = render("Schedules", &[entry], start, 1).unwrap();
    assert!(!calendar.contains("BEGIN:VEVENT"));
}

#[test]
fn cron_horizon_is_clamped_and_expanded_as_utc_events() {
    let start = Utc.with_ymd_and_hms(2026, 9, 1, 7, 0, 0).unwrap();
    let entry = entry(ScheduleRecurrence::Cron {
        expression: "0 3 * * *".into(),
    });
    let calendar = render("Schedules", &[entry.clone()], start, 0).unwrap();
    let unclamped = render("Schedules", &[entry], start, 1).unwrap();
    let without_stamp = |value: &str| {
        value
            .lines()
            .filter(|line| !line.starts_with("DTSTAMP:"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(without_stamp(&calendar), without_stamp(&unclamped));
    assert_eq!(calendar.matches("BEGIN:VEVENT").count(), 2);
    assert!(calendar.contains("DTSTART:20260901T070000Z\r\n"));
    assert!(calendar.contains("DTSTART:20260902T070000Z\r\n"));
    assert!(!calendar.contains("RRULE:"));
}

#[test]
fn date_properties_fall_back_to_utc_for_unknown_timezones() {
    let start = Utc.with_ymd_and_hms(2026, 9, 1, 7, 0, 0).unwrap();
    for zone in [None, Some("UTC"), Some("invalid")] {
        assert_eq!(
            date_property("DTSTART", start, zone),
            "DTSTART:20260901T070000Z"
        );
    }
}
