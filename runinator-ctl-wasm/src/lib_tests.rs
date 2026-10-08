//! covers the browser JSON request and response boundary.

use super::*;
use runinator_ctl_core::console;
use serde_json::Value;

#[test]
fn wraps_each_operation_in_the_success_envelope() {
    let cases = [
        (
            json!({ "op": "catalog" }),
            serde_json::to_value(console::command_specs()).unwrap(),
        ),
        (
            json!({ "op": "parse", "line": ":runs list --status running --json" }),
            serde_json::to_value(
                console::parse_line(":runs list --status running --json").unwrap(),
            )
            .unwrap(),
        ),
        (
            json!({ "op": "complete", "line": "  :workfl" }),
            serde_json::to_value(console::complete("  :workfl")).unwrap(),
        ),
        (
            json!({ "op": "is_submittable", "source": "workflow \"x\" v1 {" }),
            Value::Bool(false),
        ),
        (
            json!({ "op": "is_submittable", "source": ":help" }),
            Value::Bool(true),
        ),
    ];
    for (request, value) in cases {
        let response: Value = serde_json::from_str(&invoke(&request.to_string())).unwrap();
        assert_eq!(response, json!({ "ok": true, "value": value }));
    }
}

#[test]
fn preserves_empty_parse_and_ignored_request_fields() {
    let response: Value =
        serde_json::from_str(&invoke(r#"{"op":"parse","line":" : ","extra":true}"#)).unwrap();
    assert_eq!(
        response,
        json!({ "ok": true, "value": { "kind": "empty" } })
    );
}

#[test]
fn preserves_request_deserialization_errors() {
    for request in [
        "{",
        "null",
        "{}",
        r#"{"op":"unknown"}"#,
        r#"{"op":"parse"}"#,
        r#"{"op":"complete","line":42}"#,
        r#"{"op":"is_submittable","source":null}"#,
        r#"{"op":"catalog"} trailing"#,
    ] {
        let error = serde_json::from_str::<Request>(request)
            .err()
            .unwrap()
            .to_string();
        let response: Value = serde_json::from_str(&invoke(request)).unwrap();
        assert_eq!(response, json!({ "ok": false, "error": error }));
    }
}

#[test]
fn preserves_console_parse_errors() {
    for line in [
        ":help 'unfinished",
        ":runs list --missing",
        ":not-a-command",
    ] {
        let request = json!({ "op": "parse", "line": line });
        let response: Value = serde_json::from_str(&invoke(&request.to_string())).unwrap();
        assert_eq!(
            response,
            json!({ "ok": false, "error": console::parse_line(line).unwrap_err() })
        );
    }
}
