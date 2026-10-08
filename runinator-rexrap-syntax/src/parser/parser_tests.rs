//! ingress parsing, shared compute bodies, and literal error contracts.
use super::*;

#[test]
fn ingress_preserves_route_order_values_and_spans() {
    let src = r#"ingress scope "orders" {
        on "ready" when active if "/id" == 3 if "/seen" exists 9 -> dispatch "refresh"
        on "finished" when terminal -> record
    }"#;
    let pair = RexRapParser::parse(Rule::ingress_decl, src)
        .unwrap()
        .next()
        .unwrap();
    let ingress = parse_ingress_decl(pair).unwrap();
    assert_eq!(ingress.scope, "orders");
    assert_eq!(ingress.span, Span::new(0, src.len()));
    let first = &ingress.routes[0];
    assert_eq!(first.event_type, "ready");
    assert_eq!(first.lifecycle, "active");
    assert_eq!(first.action, "dispatch");
    assert_eq!(first.intent.as_deref(), Some("refresh"));
    assert!(src[first.span.start..first.span.end].starts_with("on \"ready\""));
    let predicate = &first.predicates[0];
    assert_eq!(predicate.pointer, "/id");
    assert_eq!(predicate.operator, "==");
    assert!(matches!(
        predicate.value.as_ref().unwrap().kind,
        ExprKind::Int(3)
    ));
    assert!(src[predicate.span.start..predicate.span.end].starts_with("if \"/id\""));
    assert_eq!(first.predicates[1].operator, "exists");
    assert_eq!(first.predicates[1].value, None);
    assert_eq!(ingress.routes[1].event_type, "finished");
    assert_eq!(ingress.routes[1].action, "record");
    assert_eq!(ingress.routes[1].intent, None);
}

#[test]
fn exists_still_parses_its_value_before_discarding_it() {
    let src = r#"ingress scope "orders" { on "ready" when active if "/id" exists dir("x", true, 0) -> start }"#;
    let pair = RexRapParser::parse(Rule::ingress_decl, src)
        .unwrap()
        .next()
        .unwrap();
    let err = parse_ingress_decl(pair).unwrap_err();
    let start = src.find("dir(").unwrap();
    let end = src.find(" ->").unwrap();
    match err {
        RexRapError::Syntax { span, message } => {
            assert_eq!(span, Span::new(start, end));
            assert_eq!(message, "dir() depth must be at least 1");
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn function_and_compute_bodies_use_the_same_line_parser() {
    let body = "{ let x: int = 1 if x > 0 { return x } else { return 0 } }";
    let src = format!("fn choose() = {body}");
    let module = parse_console_module(&src).unwrap();
    let FnBody::Block(lines) = &module.functions[0].body else {
        panic!("expected block")
    };
    // align the fragment's byte offsets with the function body before comparing spans.
    let fragment_src = format!("{}{body}", " ".repeat(src.find('{').unwrap()));
    let fragment = parse_do_fragment(&fragment_src).unwrap();
    assert_eq!(*lines, fragment);
    assert_eq!(lines.len(), 2);
    assert!(matches!(lines[0], ComputeLine::Let { .. }));
    assert!(matches!(lines[1], ComputeLine::If { .. }));
}

#[test]
fn plain_strings_reject_interpolation_with_the_existing_error() {
    let err = parse_expression_fragment(r#"file("a${value}b")"#).unwrap_err();
    assert!(
        matches!(err, RexRapError::Lower(message) if message == "interpolation is not allowed in this position")
    );
    assert_eq!(
        parse_number("9223372036854775808", Span::new(2, 21))
            .unwrap_err()
            .to_string(),
        "REXRAP002 - syntax error at 2..21: invalid integer '9223372036854775808'"
    );
}
