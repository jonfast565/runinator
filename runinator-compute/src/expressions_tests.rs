use runinator_models::json;

use super::*;

#[test]
fn resolves_references_inside_literal_arrays_and_objects() {
    let value = json!({
        "rows": [
            { "id": { "$ref": { "input": ["id"] } } },
            { "$call": "add", "args": [1, 2] }
        ]
    });
    assert_eq!(
        resolve_value_refs(&value, &json!({ "input": { "id": "A-1" } })).unwrap(),
        json!({ "rows": [{ "id": "A-1" }, 3] })
    );
}

#[test]
fn declarative_calls_cannot_dispatch() {
    let error = resolve_value_refs(
        &json!({ "$call": "http_get", "args": ["https://example.test"] }),
        &Value::Null,
    )
    .expect_err("durable calls must yield rather than run in a reducer");
    assert!(matches!(error, WorkflowValidationError::InvalidValueRef(_)));
}
