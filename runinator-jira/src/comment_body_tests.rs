use super::*;
use serde_json::json;

#[test]
fn ignores_missing_and_non_object_bodies() {
    for body in [
        None,
        Some(json!("legacy")),
        Some(json!([])),
        Some(Value::Null),
    ] {
        assert_eq!(render_comment_body(body.as_ref()), "");
    }
}

#[test]
fn renders_nested_blocks_and_leaf_nodes() {
    let body = json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [
            {"type": "mention", "attrs": {"text": "@Dev"}},
            {"type": "hardBreak"},
            {"type": "text", "text": "hello", "content": [{"type": "text", "text": "ignored"}]}
        ]},
        {"type": "paragraph"}, {"type": "paragraph"},
        {"type": "listItem", "content": [{"type": "text", "text": "item"}]},
        {"type": "mediaSingle", "content": [{"type": "media", "attrs": {"__fileName": "shot.png"}}]},
        {"type": "mediaInline"}
    ]});
    assert_eq!(
        render_comment_body(Some(&body)),
        "@Dev\nhello\n\n- item\n[image: shot.png]\n[image: image]"
    );
}

#[test]
fn retains_alt_precedence_even_when_it_is_not_text() {
    let body = json!({"type": "media", "attrs": {"alt": false, "__fileName": "shot.png"}});
    assert_eq!(render_comment_body(Some(&body)), "[image: image]");
}
