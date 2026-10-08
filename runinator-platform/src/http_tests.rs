use super::*;
#[test]
fn headers_validate_in_order_and_override_case_insensitively() {
    let headers = header_map([
        ("X-Test", "first"),
        ("x-test", "second"),
        ("Authorization", "Bearer secret"),
    ])
    .unwrap();
    assert_eq!(headers["x-test"], "second");
    assert!(headers[AUTHORIZATION].is_sensitive());
    assert!(header_map([("x-test", "bad\r\n"), ("X-Test", "valid")]).is_err());
    assert!(bearer_headers(Some("bad\r\n")).is_none());
    assert!(bearer_headers(Some("")).is_none());
    assert_eq!(
        bearer_headers(Some(" token ")).unwrap()[AUTHORIZATION],
        "Bearer  token "
    );
}
#[test]
fn url_operations_preserve_the_two_existing_join_contracts() {
    let base = Url::parse("http://localhost/api").unwrap();
    assert_eq!(
        join_url(&base, "/runs").unwrap().as_str(),
        "http://localhost/runs"
    );
    assert_eq!(
        append_url_path(base.as_str(), "/runs?limit=2")
            .unwrap()
            .as_str(),
        "http://localhost/api/runs?limit=2"
    );
    assert_eq!(
        decode_query("key=a+b&key=%2F&bad=%é"),
        vec![
            ("key".into(), "a+b".into()),
            ("key".into(), "/".into()),
            ("bad".into(), "%é".into())
        ]
    );
    let mut spec = RequestSpec::get(Url::parse("http://localhost/?first=1").unwrap());
    spec.query = vec![("key".into(), "a+b".into()), ("key".into(), "é".into())];
    assert_eq!(
        spec.resolved_url().as_str(),
        "http://localhost/?first=1&key=a%2Bb&key=%C3%A9"
    );
}
