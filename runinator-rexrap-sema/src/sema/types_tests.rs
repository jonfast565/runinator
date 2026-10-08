//! higher-order predicate result types and diagnostic ordering.
use super::*;

fn env() -> Env {
    Env {
        input: RuninatorType::Any,
        named: NamedTypes::new(),
        node_outputs: HashMap::new(),
        provider_actions: HashMap::new(),
        provider_catalog_present: false,
        type_policy: TypePolicy::Strict,
        workflow_signatures: HashMap::new(),
        scope: Vec::new(),
        prev: RuninatorType::Any,
    }
}

#[test]
fn predicates_preserve_result_types_and_lambda_errors() {
    let env = env();
    let span = Span::new(10, 20);
    let collection = Expr::new(
        ExprKind::Array(vec![Expr::new(ExprKind::Int(1), span)]),
        span,
    );
    for (name, expected) in [
        ("filter", RuninatorType::array(RuninatorType::Integer)),
        (
            "find",
            RuninatorType::Union(vec![RuninatorType::Integer, RuninatorType::Null]),
        ),
        ("any", RuninatorType::Boolean),
        ("all", RuninatorType::Boolean),
    ] {
        for (body, invalid) in [(ExprKind::Bool(true), false), (ExprKind::Int(1), true)] {
            let lambda = Expr::new(
                ExprKind::Lambda {
                    params: vec!["item".into()],
                    body: Box::new(Expr::new(body, span)),
                },
                span,
            );
            let mut diagnostics = Vec::new();
            assert_eq!(
                env.infer_higher_order_call_type(
                    name,
                    &[collection.clone(), lambda],
                    span,
                    &mut diagnostics
                ),
                expected
            );
            let mut expected_diagnostics = Vec::new();
            if invalid {
                check_assignable(
                    &RuninatorType::Integer,
                    &RuninatorType::Boolean,
                    &format!("'{name}' lambda"),
                    span,
                    &mut expected_diagnostics,
                );
            }
            assert_eq!(diagnostics, expected_diagnostics);
        }
    }
}

#[test]
fn collection_errors_precede_missing_predicate_errors() {
    let env = env();
    let span = Span::new(10, 20);
    for name in ["filter", "find", "any", "all"] {
        let mut diagnostics = Vec::new();
        env.infer_higher_order_call_type(
            name,
            &[Expr::new(ExprKind::Int(1), span)],
            span,
            &mut diagnostics,
        );
        assert_eq!(
            diagnostics,
            vec![
                Diagnostic::error(span, format!("'{name}' expects an array, got integer")),
                Diagnostic::error(span, format!("'{name}' is missing a lambda argument")),
            ]
        );
    }
}
