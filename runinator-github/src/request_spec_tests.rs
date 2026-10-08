use super::*;

#[test]
fn pagination_preserves_existing_query_order_and_omits_missing_values() {
    for (per_page, page, expected) in [
        (None, None, vec![]),
        (Some(0), None, vec![("per_page", "0")]),
        (None, Some(2), vec![("page", "2")]),
        (Some(100), Some(2), vec![("per_page", "100"), ("page", "2")]),
    ] {
        let mut spec = get(
            &Url::parse(crate::API_ROOT).unwrap(),
            "/repos/octo/example".into(),
        )
        .unwrap();
        spec.query.push(("state".into(), "open".into()));
        pagination(&mut spec, per_page, page);
        let expected: Vec<(String, String)> = std::iter::once(("state", "open"))
            .chain(expected)
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        assert_eq!(spec.query, expected);
    }
}
