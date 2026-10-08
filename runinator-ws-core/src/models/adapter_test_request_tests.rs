use super::*;

fn requests(
    headers: BTreeMap<String, String>,
    body: String,
) -> (AdapterTestRequest, AdapterDraftTestRequest) {
    let live = AdapterTestRequest {
        headers: headers.clone(),
        body_base64: body.clone(),
        configuration: None,
        authentication: None,
    };
    let draft = serde_json::from_value(serde_json::json!({
        "draft": { "name": "test", "kind": "webhook", "kind_version": "1" },
        "headers": headers, "body_base64": body,
    }))
    .unwrap();
    (live, draft)
}

#[test]
fn header_errors_keep_their_paths_messages_and_precedence() {
    for (headers, path, message) in [
        (
            (0..129)
                .map(|i| (format!("header{i}"), String::new()))
                .collect(),
            "headers",
            "must contain at most 128 headers",
        ),
        (
            BTreeMap::from([("bad name".into(), "\n".into())]),
            "headers.bad name",
            "may contain only letters, numbers, '-', '_', '.', '/', and ':'",
        ),
        (
            BTreeMap::from([("valid".into(), "\n".into())]),
            "headers.valid",
            "must not contain line breaks",
        ),
    ] {
        let (live, draft) = requests(headers, String::new());
        let live_error = live.validate().unwrap_err();
        let draft_error = draft.validate().unwrap_err();
        assert_eq!(live_error.path, path);
        assert_eq!(draft_error.path, live_error.path);
        assert_eq!(draft_error.message, live_error.message);
        assert_eq!(live_error.message, message);
    }
}

#[test]
fn body_limits_and_draft_validation_order_remain_distinct() {
    let (live, mut draft) = requests(BTreeMap::new(), "x".repeat(2 * 1024 * 1024 + 1));
    assert!(live.validate().is_ok());
    assert_eq!(draft.validate().unwrap_err().path, "body_base64");
    draft.draft.name = " ".into();
    draft.headers.insert("header".into(), "\n".into());
    assert_eq!(draft.validate().unwrap_err().path, "name");
}
