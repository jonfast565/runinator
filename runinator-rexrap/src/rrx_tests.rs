use super::*;

#[test]
fn separates_multiple_top_level_block_types() {
    let blocks = parse_rrx_blocks(
        r#"language rexrap-1
package { name: "demo" }
settings { secret app.token = "x" }
workflow "A" v1 { let x = console.run() }
pipeline "All" { workflow "A" }
workflow "B" v1 { let y = console.run() }
tests { case "smoke" {} }"#,
    )
    .expect("blocks");
    assert!(blocks.workflows.contains("workflow \"A\""));
    assert!(blocks.workflows.contains("workflow \"B\""));
    assert!(blocks.pipelines.contains("pipeline \"All\""));
    assert_eq!(blocks.settings.len(), 1);
    assert_eq!(blocks.tests.len(), 1);
    assert!(blocks.language_header);
}

#[test]
fn keeps_namespace_blocks_with_workflow_source() {
    let blocks = parse_rrx_blocks(
        r#"language rexrap-1
namespace acme.billing {
  workflow "Reconcile" v1 { key reconcile do { let x = console.run() } }
}"#,
    )
    .expect("namespace block");

    assert!(blocks.workflows.contains("namespace acme.billing"));
    assert!(blocks.workflows.contains("workflow \"Reconcile\""));
}

#[test]
fn structural_return_type_and_body_share_the_same_declaration_boundary() {
    let workflow = r#"workflow "A" v1 returns { result: string } // body follows
{ do { compute { return { result: "brace } and {" } } } }"#;
    let source = format!("package {{}}\n{workflow}\nsettings {{ config app.x = 1 }}");
    let blocks = parse_rrx_blocks(&source).expect("blocks");
    let spans = workflow_declaration_spans(&source).expect("spans");
    assert_eq!(spans.len(), 1);
    assert_eq!(&source[spans[0].clone()], workflow);
    assert_eq!(blocks.workflows, format!("{workflow}\n"));
    assert_eq!(blocks.settings, [" config app.x = 1 "]);
}

#[test]
fn declaration_scanners_preserve_error_spans_and_messages() {
    for (source, expected_span, expected_message) in [
        (
            "workflow missing",
            Span::new(0, 8),
            "top-level `workflow` declaration needs a block",
        ),
        (
            "workflow {",
            Span::new(9, 10),
            "unterminated top-level RexRap block",
        ),
        (
            "workflow returns {} {",
            Span::new(20, 21),
            "unterminated top-level RexRap block",
        ),
    ] {
        for error in [
            parse_rrx_blocks(source).unwrap_err(),
            workflow_declaration_spans(source).unwrap_err(),
        ] {
            let RexRapError::Syntax { span, message } = error else {
                panic!("unexpected error: {error:?}");
            };
            assert_eq!(span, expected_span);
            assert_eq!(message, expected_message);
        }
    }
}
