use super::*;

/// errors produced while compiling or decompiling rexrap.
#[derive(Debug, Error)]
pub enum RexRapError {
    /// the grammar rejected the source. carries pest's rendered message, and the position it
    /// rejected at when the parser could report one. without the span the caret renderer had
    /// nothing to anchor to, so the single most common authoring error was the one diagnostic that
    /// underlined the whole file instead of the offending token.
    #[error("REXRAP001 - parse error:\n{message}")]
    Parse { span: Option<Span>, message: String },

    /// the parse tree was structurally valid but semantically malformed.
    #[error("REXRAP002 - syntax error at {}..{}: {message}", span.start, span.end)]
    Syntax { span: Span, message: String },

    /// semantic analysis rejected the document (bad reference, type mismatch, scope error).
    #[error("REXRAP003 - semantic error at {}..{}: {message}", span.start, span.end)]
    Semantic { span: Span, message: String },

    /// lowering the ast to the json model failed.
    #[error("REXRAP004 - lowering error: {0}")]
    Lower(String),

    /// the lowered definition failed the shared workflow validator.
    #[error("REXRAP005 - validation error: {0}")]
    Validation(String),

    /// decompiling a json definition back to rexrap failed.
    #[error("REXRAP006 - decompile error: {0}")]
    Decompile(String),
}

impl EngineErrors for RexRapError {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}

impl RexRapError {
    pub fn syntax(span: Span, message: impl Into<String>) -> Self {
        Self::Syntax {
            span,
            message: message.into(),
        }
    }

    pub fn semantic(span: Span, message: impl Into<String>) -> Self {
        Self::Semantic {
            span,
            message: message.into(),
        }
    }

    pub fn lower(message: impl Into<String>) -> Self {
        Self::Lower(message.into())
    }

    /// a parse failure with no position: the parser could not say where.
    pub fn parse(message: impl Into<String>) -> Self {
        Self::Parse {
            span: None,
            message: message.into(),
        }
    }

    /// a parse failure anchored at the position the grammar rejected.
    pub fn parse_at(span: Span, message: impl Into<String>) -> Self {
        Self::Parse {
            span: Some(span),
            message: message.into(),
        }
    }

    /// the source position this error points at, for callers that anchor their own diagnostics.
    pub fn span(&self) -> Option<Span> {
        match self {
            Self::Syntax { span, .. } | Self::Semantic { span, .. } => Some(*span),
            Self::Parse { span, .. } => *span,
            _ => None,
        }
    }

    /// render this error against the source. span-carrying variants become caret snippets; the
    /// rest fall back to their `Display`.
    pub fn render(&self, src: &str) -> String {
        match self {
            Self::Parse {
                span: Some(span),
                message,
            } => render_snippet(
                src,
                *span,
                "error",
                &format!("{} - {}", PARSE.code, parse_summary(message)),
            ),
            Self::Syntax { span, message } => {
                render_snippet(src, *span, "error", &format!("{} - {message}", SYNTAX.code))
            }
            Self::Semantic { span, message } => render_snippet(
                src,
                *span,
                "error",
                &format!("{} - {message}", SEMANTIC.code),
            ),
            other => other.to_string(),
        }
    }
}
