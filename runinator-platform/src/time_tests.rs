use super::*;

#[test]
fn converts_seconds_and_milliseconds_to_utc() {
    assert_eq!(from_unix_seconds(1_000).unwrap().timestamp(), 1_000);
    assert_eq!(
        from_unix_millis_or_seconds(1_234_567_890_123)
            .unwrap()
            .timestamp_subsec_millis(),
        123
    );
}

#[test]
fn formats_and_parses_common_durations() {
    assert_eq!(format_duration(Duration::from_secs(125)), "2m 05s");
    assert_eq!(parse_duration("2h").unwrap(), Duration::from_secs(7_200));
    assert_eq!(parse_optional_duration("off").unwrap(), None);
}

#[test]
fn optional_durations_share_normalization_and_zero_clamping() {
    for value in [" 2H ", "3minutes", "0s", "0weeks"] {
        assert_eq!(
            parse_optional_duration(value).unwrap(),
            Some(parse_duration(value).unwrap())
        );
    }
    assert_eq!(parse_duration("0s").unwrap(), Duration::from_secs(1));
    for value in [" OFF ", "None", "DISABLED"] {
        assert_eq!(parse_optional_duration(value).unwrap(), None);
    }
}

#[test]
fn duration_errors_preserve_original_input_and_validation_order() {
    let cases = [
        ("  ", "duration cannot be empty"),
        (
            "12",
            "invalid duration '12', expected values like 30m, 1h, 90d",
        ),
        (
            "s",
            "invalid duration 's', expected values like 30m, 1h, 90d",
        ),
        (
            " 2FORTNIGHTS ",
            "unknown duration unit 'fortnights' in ' 2FORTNIGHTS '",
        ),
        ("18446744073709551615w", "duration is too large"),
        (
            "18446744073709551616unknown",
            "number too large to fit in target type",
        ),
    ];
    for (value, expected) in cases {
        let required = parse_duration(value).unwrap_err();
        let optional = parse_optional_duration(value).unwrap_err();
        assert_eq!(required.kind(), std::io::ErrorKind::Other);
        assert_eq!(required.to_string(), expected);
        assert_eq!(optional.kind(), required.kind());
        assert_eq!(optional.to_string(), expected);
    }
}

#[test]
fn shared_parsing_keeps_utc_and_explicit_timeout_defaults() {
    assert_eq!(
        parse_rfc3339("2026-10-08T12:00:00-04:00")
            .unwrap()
            .to_rfc3339(),
        "2026-10-08T16:00:00+00:00"
    );
    assert_eq!(
        parse_date_pattern("2026-10-08", "%Y-%m-%d")
            .unwrap()
            .format("%H")
            .to_string(),
        "00"
    );
    assert_eq!(
        timeout_seconds(-1, Duration::from_secs(30)),
        Duration::from_secs(30)
    );
    assert_eq!(
        timeout_seconds(0, Duration::from_secs(60)),
        Duration::from_secs(60)
    );
    assert_eq!(
        timeout_seconds(7, Duration::from_secs(60)),
        Duration::from_secs(7)
    );
    assert!(add_seconds(chrono::DateTime::<Utc>::MAX_UTC, 1).is_none());
    assert!(add_seconds(Utc::now(), i64::MAX).is_none());
}
