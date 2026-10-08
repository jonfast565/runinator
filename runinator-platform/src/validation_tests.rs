//! Validation bounds and error contracts.

use super::*;

#[test]
fn optional_values_skip_absence_and_preserve_required_errors() {
    assert!(optional_text("name", None, 10).is_ok());
    assert!(optional_email("email", None).is_ok());
    for value in ["", "  ", "eleven chars", "bad\0text", "valid"] {
        assert_eq!(
            optional_text("name", Some(value), 10),
            required_text("name", value, 10)
        );
        assert_eq!(optional_email("email", Some(value)), email("email", value));
    }
}

#[test]
fn serialized_values_keep_dynamic_bounds_and_codec_errors() {
    let mut value = Value::Null;
    for _ in 0..DYNAMIC_VALUE_MAX_DEPTH {
        value = Value::Array(vec![value]);
    }
    assert_eq!(
        serialized("request", &value),
        dynamic_value("request", &value)
    );

    let invalid_keys = BTreeMap::from([(vec![1, 2], "value")]);
    assert_eq!(
        serialized("request", &invalid_keys)
            .unwrap_err()
            .to_string(),
        "request: could not be inspected: key must be a string"
    );
}

#[test]
fn required_text_rejects_whitespace_and_overflow() {
    assert_eq!(
        required_text("name", "  ", 10).unwrap_err().to_string(),
        "name: is required"
    );
    assert!(required_text("name", "eleven chars", 10).is_err());
}

#[test]
fn identifiers_reject_shell_and_space_characters() {
    assert!(identifier("key", "valid/key-1.0").is_ok());
    assert!(identifier("key", "not valid").is_err());
    assert!(identifier("key", "$(unsafe)").is_err());
}

#[test]
fn urls_require_an_absolute_http_scheme() {
    assert!(http_url("url", "https://runinator.example/api").is_ok());
    assert!(http_url("url", "https://").is_err());
    assert!(http_url("url", "file:///tmp/runinator").is_err());
    assert!(http_url("url", "runinator.example").is_err());
}

#[test]
fn emails_require_a_local_and_domain_part() {
    assert!(email("email", "operator@runinator.example").is_ok());
    assert!(email("email", "operator").is_err());
    assert!(email("email", "operator@@runinator.example").is_err());
}

#[test]
fn dynamic_values_reject_excessive_nesting() {
    let mut value = Value::Null;
    for _ in 0..DYNAMIC_VALUE_MAX_DEPTH {
        value = Value::Array(vec![value]);
    }
    assert_eq!(
        value.validate().unwrap_err().to_string(),
        "payload: must be nested at most 64 levels"
    );
}

#[test]
fn lexical_paths_environment_names_and_value_paths_preserve_contracts() {
    assert!(validate_relative_path("assets/é.png").is_ok());
    for path in ["", "/root", "a/../b", "a//b", "a\\b"] {
        assert!(validate_relative_path(path).is_err());
    }
    assert!(is_portable_environment_name("_NAME_1"));
    assert!(!is_portable_environment_name("1NAME"));
    let error = required_text("nested.field", "", 4).unwrap_err();
    assert_eq!(error.path, "nested.field");
}

#[test]
fn node_budget_includes_the_root_and_keeps_the_field_path() {
    let mut children = vec![Value::Null; DYNAMIC_VALUE_MAX_NODES - 1];
    assert!(dynamic_value("input", &Value::Array(children.clone())).is_ok());
    children.push(Value::Null);
    let error = dynamic_value("input", &Value::Array(children)).unwrap_err();
    assert_eq!(error.path, "input");
    assert_eq!(error.message, "must contain at most 100000 values");
}
