use super::*;
#[test]
fn percent_contracts_handle_unicode_invalid_escapes_and_literal_plus() {
    assert_eq!(percent_encode("é/a+ b", true), "%C3%A9%2Fa%2B%20b");
    assert_eq!(percent_encode("a/b", false), "a/b");
    assert_eq!(percent_decode("%C3%A9/a+b"), Some("é/a+b".into()));
    for bad in ["%", "%a", "%é", "%FF"] {
        assert!(percent_decode(bad).is_none());
    }
    assert_eq!(percent_decode_lossy("%é+%2F"), "%é+/");
}
#[test]
fn strict_and_tolerant_base64_keep_their_contracts() {
    assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
    assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
    assert!(base64_decode("a GVs bG8").is_err());
    assert_eq!(base64_decode_tolerant("a GVs bG8").unwrap(), b"hello");
    assert_eq!(
        base64_decode_tolerant("!").unwrap_err(),
        "'!' is not base64"
    );
}

#[test]
fn standard_codec_retains_the_http_providers_legacy_contract() {
    use base64_legacy::Engine;
    for length in 0..128 {
        let bytes = (0..length).map(|index| index as u8).collect::<Vec<_>>();
        let legacy = base64_legacy::engine::general_purpose::STANDARD.encode(&bytes);
        assert_eq!(base64_encode(&bytes), legacy);
        assert_eq!(base64_decode(&legacy).unwrap(), bytes);
    }
    for text in ["a", "abc", "a===", "a b=", "_w==", "!!!!", "Zh=="] {
        let legacy = base64_legacy::engine::general_purpose::STANDARD
            .decode(text)
            .unwrap_err()
            .to_string();
        assert_eq!(
            base64_error_legacy(&base64_decode(text).unwrap_err()),
            legacy
        );
    }
}
