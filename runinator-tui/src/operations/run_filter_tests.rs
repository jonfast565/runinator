use super::*;

#[test]
fn filters_reset_search_fields_and_preserve_paging_options() {
    let request = RunPageRequest {
        cursor: Some("old-page".into()),
        status: Some("failed".into()),
        created_from: Some(1),
        created_to: Some(2),
        descending: true,
        limit: 17,
        ..Default::default()
    };
    let cleared = parse(request.clone(), " ").unwrap();
    assert!(cleared.cursor.is_none());
    assert!(cleared.status.is_none());
    assert!(cleared.created_from.is_none());
    assert!(cleared.created_to.is_none());
    assert!(cleared.descending);
    assert_eq!(cleared.limit, 17);

    let filtered = parse(
        request,
        "status=failed from=2026-01-01 to=2026-01-01 order=asc",
    )
    .unwrap();
    assert_eq!(filtered.status.as_deref(), Some("failed"));
    assert_eq!(filtered.created_from, Some(1767225600));
    assert_eq!(filtered.created_to, Some(1767311999));
    assert!(!filtered.descending);
    assert_eq!(filtered.limit, 17);
}

#[test]
fn repeated_terms_use_the_last_value() {
    let request = parse(
        RunPageRequest::default(),
        "status=failed status=all order=asc order=desc",
    )
    .unwrap();
    assert!(request.status.is_none());
    assert!(request.descending);
}

#[test]
fn invalid_filters_preserve_error_text_and_first_failure_order() {
    for (source, expected) in [
        ("failed", "invalid filter term: failed"),
        ("status=unknown order=bad", "unknown run status: unknown"),
        (
            "from=2026-02-30",
            "invalid date: 2026-02-30; use YYYY-MM-DD",
        ),
        ("order=bad", "unknown filter: order"),
        ("extra=value", "unknown filter: extra"),
        (
            "from=2026-01-02 to=2026-01-01",
            "from date must be at or before to date",
        ),
    ] {
        assert_eq!(
            parse(RunPageRequest::default(), source).unwrap_err(),
            expected
        );
    }
}
