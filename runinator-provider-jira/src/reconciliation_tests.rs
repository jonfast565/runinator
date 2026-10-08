use super::*;

#[test]
fn operation_key_preserves_explicit_precedence_and_whitespace() {
    let fallback = Some("fallback".to_owned());
    assert_eq!(
        operation_key(Some(" explicit ".into()), &fallback).unwrap(),
        " explicit "
    );
    assert_eq!(operation_key(None, &fallback).unwrap(), "fallback");
    for explicit in [Some(String::new()), Some(" \t".into())] {
        assert_eq!(
            operation_key(explicit, &fallback).unwrap_err().to_string(),
            MISSING_OPERATION_KEY.bare().to_string()
        );
    }
    assert!(operation_key(None, &None).is_err());
    assert!(operation_key(None, &Some(" ".into())).is_err());
}
