//! completion ordering, scope traversal, and lookup precedence.

use super::*;

#[test]
fn bare_completion_keeps_construct_before_colliding_provider() {
    let response = complete_bare(
        &[ProviderMetadata {
            name: "await".into(),
            actions: Vec::new(),
            metadata: Default::default(),
        }],
        &CompletionContext::default(),
        3,
        7,
    );
    assert_eq!(
        (response.replace_start_byte, response.replace_end_byte),
        (3, 7)
    );
    assert!(
        response
            .items
            .windows(2)
            .all(|pair| pair[0].label < pair[1].label)
    );
    let item = response
        .items
        .iter()
        .find(|item| item.label == "await")
        .unwrap();
    assert_eq!(item.kind, "keyword");
    assert_eq!(item.insert_text, "let ${name} = await ${handle}");
}

#[test]
fn context_preserves_nested_binding_visibility() {
    for (region, visible) in [
        ("if true { BODY } else {}", true),
        (r#"mutex "scope-lock" { BODY }"#, true),
        ("try { BODY } catch {} finally {}", true),
        ("try {} catch { BODY } finally {}", true),
        ("try {} catch {} finally { BODY }", true),
        ("if false {} else { BODY }", true),
        (r#"parallel { branch "first" { BODY } }"#, true),
        ("race { branch { BODY } branch {} }", true),
        ("while true limit 2 { BODY }", false),
    ] {
        let body = r#"let earlier: string = demo.run()
            output { emit "seen" { value: earlier } }
            let later: integer = demo.run()"#;
        let source = format!(
            "workflow \"Scope\" v1 {{ do {{ {} }} }}",
            region.replace("BODY", body)
        );
        parse_document(&source).expect("valid scope fixture");
        let cursor = source.find("value: earlier").unwrap() + "value: ".len();
        let context = completion_context(&source, cursor, &[]);
        assert_eq!(
            context.bindings.contains_key("earlier"),
            visible,
            "{region}"
        );
        assert!(!context.bindings.contains_key("later"), "{region}");
        assert!(context.labels.contains("earlier"), "{region}");
        assert!(context.labels.contains("later"), "{region}");
        if visible {
            assert_eq!(context.prev, RuninatorType::String, "{region}");
        }
    }
}
