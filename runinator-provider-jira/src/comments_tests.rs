use super::*;

#[test]
fn comment_payload_preserves_text_and_adf_shape() {
    let text = "quoted \"text\"\n\n[runinator-operation:key]";
    let payload = comment_payload(text);
    assert_eq!(
        payload,
        json!({
            "body": {
                "type": "doc",
                "version": 1,
                "content": [{
                    "type": "paragraph",
                    "content": [{ "type": "text", "text": text }]
                }]
            }
        })
    );
    assert_eq!(
        runinator_jira::render_comment_body(payload.get("body")),
        text
    );
}
