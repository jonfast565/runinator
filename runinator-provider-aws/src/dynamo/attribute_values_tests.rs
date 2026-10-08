use super::*;
use serde_json::json;

#[test]
fn plain_and_typed_values_share_recursive_conversion() {
    let plain = json!(["text", 12, true, null, {"field": [false]}]);
    let typed = json!({"l": [{"s": "text"}, {"n": 12}, {"bool": true}, {"null": true}, {"m": {"field": {"L": [false]}}}]});
    assert_eq!(
        json_to_attribute_value(&plain).unwrap(),
        json_to_attribute_value(&typed).unwrap()
    );
}

#[test]
fn typed_value_precedence_and_fallback_are_preserved() {
    assert_eq!(
        json_to_attribute_value(&json!({"S": "first", "N": "2"})).unwrap(),
        AttributeValue::S("first".into())
    );
    let value = json_to_attribute_value(&json!({"S": 42})).unwrap();
    assert_eq!(value.as_m().unwrap()["S"], AttributeValue::N("42".into()));
    assert_eq!(
        attribute_value_to_json(&AttributeValue::Null(false)),
        JsonValue::Null
    );
}

#[test]
fn sets_and_binary_values_preserve_export_representation() {
    for (input, expected) in [
        (json!({"B": "AAH/"}), json!("AAH/")),
        (json!({"BS": ["AA==", "AQ=="]}), json!(["AA==", "AQ=="])),
        (json!({"SS": ["a", "b"]}), json!(["a", "b"])),
        (json!({"NS": ["1.00", 2]}), json!(["1.00", "2"])),
    ] {
        assert_eq!(
            attribute_value_to_json(&json_to_attribute_value(&input).unwrap()),
            expected
        );
    }
    for (input, detail) in [
        (json!({"SS": [1]}), "SS entries must be strings"),
        (json!({"NS": [true]}), "NS entries must be numeric strings"),
        (json!({"BS": [false]}), "BS entries must be base64 strings"),
    ] {
        let error = json_to_attribute_value(&input).unwrap_err().to_string();
        assert!(error.contains("AWS005"), "{error}");
        assert!(error.contains(detail), "{error}");
    }
    assert!(json_to_attribute_value(&json!({"B": "!"})).is_err());
}

#[test]
fn absent_parameters_and_empty_expression_values_remain_absent() {
    assert!(convert_partiql_parameters(None).unwrap().is_none());
    assert!(convert_partiql_parameters(Some(&[])).unwrap().is_none());
    assert!(
        convert_expression_attribute_values(&HashMap::new())
            .unwrap()
            .is_none()
    );
    let values = [json!(1), json!("second")];
    assert_eq!(
        convert_partiql_parameters(Some(&values)).unwrap().unwrap(),
        vec![
            AttributeValue::N("1".into()),
            AttributeValue::S("second".into())
        ]
    );
}

#[test]
fn table_headers_are_sorted_and_missing_cells_are_empty() {
    let items = [
        HashMap::from([("z".into(), AttributeValue::N("1.00".into()))]),
        HashMap::from([(
            "a".into(),
            AttributeValue::L(vec![AttributeValue::Bool(true)]),
        )]),
    ];
    let table = items_to_table_data(&items);
    assert_eq!(table.headers, vec!["a", "z"]);
    assert_eq!(table.rows, vec![vec!["", "1.00"], vec!["[true]", ""]]);
    let empty = items_to_table_data(&[]);
    assert!(empty.headers.is_empty());
    assert!(empty.rows.is_empty());
}
