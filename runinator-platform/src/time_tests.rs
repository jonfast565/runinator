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
