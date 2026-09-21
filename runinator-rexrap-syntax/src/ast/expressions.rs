use super::*;

// expressions ---------------------------------------------------------------

mod expr_kind;
pub use self::expr_kind::ExprKind;

mod compare_op;
pub use self::compare_op::CompareOp;

mod str_part;
pub use self::str_part::StrPart;

mod string_style;
pub use self::string_style::StringStyle;

/// the statically-known string keys an expression denotes, used to type key-driven intrinsics
/// (`at`/`pick`/`omit`): a plain string literal yields one key, a literal array of string literals
/// yields several, and anything else (interpolation, a reference, a non-string) yields `None`.
pub fn static_string_keys(expr: &Expr) -> Option<Vec<String>> {
    match &expr.kind {
        ExprKind::Str(literal) => literal_string(&literal.parts).map(|key| vec![key]),
        ExprKind::Array(items) => items
            .iter()
            .map(|item| match &item.kind {
                ExprKind::Str(literal) => literal_string(&literal.parts),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// the literal value of a string expression's parts, or `None` when it contains interpolation.
fn literal_string(parts: &[StrPart]) -> Option<String> {
    match parts {
        [] => Some(String::new()),
        [StrPart::Lit(text)] => Some(text.clone()),
        _ => None,
    }
}

mod path_seg;
pub use self::path_seg::PathSeg;

mod expr;
pub use expr::Expr;

mod string_literal;
pub use string_literal::StringLiteral;
