use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use runinator_platform::http::retry_after_seconds;

#[test]
fn retry_after_accepts_only_unsigned_seconds() {
    let mut headers = HeaderMap::new();
    assert_eq!(retry_after_seconds(&headers), None);
    for (value, expected) in [
        ("0", Some(0)),
        ("120", Some(120)),
        ("-1", None),
        ("Wed, 21 Oct 2015 07:28:00 GMT", None),
        ("18446744073709551616", None),
    ] {
        headers.insert(RETRY_AFTER, HeaderValue::from_str(value).unwrap());
        assert_eq!(retry_after_seconds(&headers), expected);
    }
    headers.insert(RETRY_AFTER, HeaderValue::from_bytes(&[0xff]).unwrap());
    assert_eq!(retry_after_seconds(&headers), None);
}
