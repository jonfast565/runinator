//! intrinsic slicing, entry decoding, and stable value rendering contracts.

use super::*;
use runinator_models::json;

#[test]
fn slicing_preserves_unicode_and_index_boundaries() {
    for (indices, expected_text, expected_items) in [
        (vec![1], "é🙂z", json!([1, 2, 3])),
        (vec![-2], "🙂z", json!([2, 3])),
        (vec![-99, 99], "aé🙂z", json!([0, 1, 2, 3])),
        (vec![1, -1], "é🙂", json!([1, 2])),
        (vec![3, 1], "", json!([])),
        (vec![99], "", json!([])),
        (vec![0, -99], "", json!([])),
    ] {
        let mut text_args = vec![Value::from("aé🙂z")];
        let mut array_args = vec![json!([0, 1, 2, 3])];
        for index in indices {
            text_args.push(Value::from(index));
            array_args.push(Value::from(index));
        }
        assert_eq!(
            call_pure("substring", &text_args).unwrap(),
            Value::from(expected_text)
        );
        assert_eq!(call_pure("slice", &array_args).unwrap(), expected_items);
    }
    assert_eq!(
        call_pure("substring", &[Value::from(""), Value::from(-1)]).unwrap(),
        Value::from("")
    );
    assert_eq!(
        call_pure("slice", &[json!([]), Value::from(-1)]).unwrap(),
        json!([])
    );
}

#[test]
fn slicing_validates_source_then_start_then_end_even_when_empty() {
    for (name, source) in [("substring", Value::from("")), ("slice", json!([]))] {
        for (args, message) in [
            (
                vec![Value::Null, Value::Null, Value::Null],
                if name == "slice" {
                    "expected an array at position 0, got null"
                } else {
                    "expected a string at position 0, got null"
                },
            ),
            (vec![source.clone()], "missing argument 1"),
            (
                vec![source.clone(), Value::Null, Value::Null],
                "expected an integer at position 1, got null",
            ),
            (
                vec![source, Value::from(99), Value::Null],
                "expected an integer at position 2, got null",
            ),
        ] {
            assert_eq!(call_pure(name, &args).unwrap_err(), err(name, message));
        }
    }
}

#[test]
fn entries_accept_both_forms_default_missing_values_and_keep_last_duplicate() {
    let entries = json!([
        {"key": "missing"},
        ["duplicate", 1],
        {"key": "duplicate", "value": 2},
        ["nested", {"items": [true, null]}]
    ]);
    assert_eq!(
        call_pure("from_entries", &[entries]).unwrap(),
        json!({"missing": null, "duplicate": 2, "nested": {"items": [true, null]}})
    );
}

#[test]
fn entries_preserve_shape_errors_and_report_the_first_invalid_entry() {
    for (item, message) in [
        (json!({}), "entry object needs a string 'key'"),
        (json!({"key": 1}), "entry object needs a string 'key'"),
        (json!([1, 2]), "entry pair key must be a string"),
        (json!(["key"]), "entry must be {key, value} or [key, value]"),
        (
            json!(["key", 1, 2]),
            "entry must be {key, value} or [key, value]",
        ),
        (Value::Null, "entry must be {key, value} or [key, value]"),
    ] {
        assert_eq!(
            call_pure("from_entries", &[Value::Array(vec![item, json!({})])]).unwrap_err(),
            err("from_entries", message)
        );
    }
}

#[test]
fn hashes_keep_their_stable_raw_string_and_json_encodings() {
    for (value, expected) in [
        (Value::from("hello"), 2_607_821_981_565_500_683_i64),
        (Value::Null, 6_601_085_983_368_743_140),
        (Value::from(false), 3_889_670_547_855_423_864),
        (Value::from(42), 571_532_774_284_038_691),
        (Value::from(2.5), 6_956_283_617_732_284_700),
        (json!([1, "x"]), 1_594_729_177_060_716_136),
        (json!({"a": 1}), 2_035_207_969_192_994_993),
    ] {
        assert_eq!(
            call_pure("hash", std::slice::from_ref(&value)).unwrap(),
            Value::from(expected)
        );
        assert_eq!(
            call_pure("hash_percent", &[value]).unwrap(),
            Value::from(expected % 100)
        );
    }
}

#[test]
fn join_preserves_scalar_and_container_rendering() {
    assert_eq!(
        call_pure(
            "join",
            &[
                json!(["hello", null, false, 42, 2.5, [1, "x"], {"a": 1}]),
                Value::from("|")
            ]
        )
        .unwrap(),
        Value::from("hello|null|false|42|2.5|[1,\"x\"]|{\"a\":1}")
    );
}
