//! literal text extraction and the narrower static key contract.
use super::*;

#[test]
fn literal_text_handles_empty_and_adjacent_parts_in_every_style() {
    for style in [
        StringStyle::Quoted,
        StringStyle::Multiline,
        StringStyle::Verbatim,
        StringStyle::VerbatimMultiline,
    ] {
        let mut literal = StringLiteral {
            style,
            parts: vec![],
        };
        assert_eq!(literal.literal_text(), Some(String::new()));
        literal.parts = vec![StrPart::Lit("α".into()), StrPart::Lit("\nβ".into())];
        assert_eq!(literal.literal_text().as_deref(), Some("α\nβ"));
        // static key inference accepts normalized single-part strings only.
        let expr = Expr::new(ExprKind::Str(literal.clone()), Span::default());
        assert_eq!(static_string_keys(&expr), None);
        literal
            .parts
            .push(StrPart::Expr(Expr::new(ExprKind::Null, Span::default())));
        assert_eq!(literal.literal_text(), None);
    }
}
