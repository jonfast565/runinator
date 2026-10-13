use super::*;
use crate::json;

#[test]
fn named_calls_keep_trailing_labels_across_json_serialization() {
    let value =
        json!({"$call":"packages.tests.images@3.resize", "args":["a.png",320], "names":["width"]});
    let expression = WorkflowExpression::try_from(&value).unwrap();
    assert!(
        matches!(&expression, WorkflowExpression::NamedCall {names, ..} if names == &["width"])
    );
    assert_eq!(Value::from(&expression), value);
    let decoded: WorkflowExpression = value.decode().unwrap();
    assert_eq!(decoded, expression);
}

#[test]
fn malformed_argument_labels_are_rejected_before_assembly() {
    for names in [
        json!("source"),
        json!(["source", "width"]),
        json!([""]),
        json!([42]),
    ] {
        let value = json!({"$call":"packages.images.resize", "args":["a.png"], "names":names});
        assert!(WorkflowExpression::try_from(&value).is_err(), "{value}");
    }
    let duplicate = json!({"$call":"packages.images.resize", "args":["a.png",320], "names":["source","source"]});
    assert!(WorkflowExpression::try_from(&duplicate).is_err());
}

#[test]
fn unnamed_calls_preserve_the_existing_wire_encoding() {
    let value = json!({"$call":"upper", "args":["hello"]});
    let expression = WorkflowExpression::try_from(&value).unwrap();
    assert!(matches!(expression, WorkflowExpression::Call { .. }));
    assert_eq!(Value::from(&expression), value);
}
