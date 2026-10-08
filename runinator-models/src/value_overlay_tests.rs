#[test]
fn overlay_preserves_unmentioned_members_and_replaces_non_objects() {
    let mut value = json!({ "nested": { "keep": true, "replace": [1, 2] }, "clear": "value" });
    value.merge_overlay(json!({ "nested": { "replace": [3], "new": 4 }, "clear": null }));
    assert_eq!(
        value,
        json!({ "nested": { "keep": true, "replace": [3], "new": 4 }, "clear": null })
    );
    value.merge_overlay(json!(["whole-value replacement"]));
    assert_eq!(value, json!(["whole-value replacement"]));
}
