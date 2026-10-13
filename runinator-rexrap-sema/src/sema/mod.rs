// semantic analysis over the rexrap ast. runs after parsing and before lowering so every
// diagnostic can anchor to a source span. four passes contribute, in order: name/reference
// resolution, scope correctness, type checking, and reachability. errors block compilation;
// warnings are advisory and surfaced through `compile_str_with_diagnostics`.
//
// diagnostics anchor at expression granularity: `Expr`/`Cond` carry their own spans, so the
// offending sub-expression (a bad operand, a missing field, an unknown reference) is the unit
// of blame. statement-level findings (duplicate/reserved ids, transition targets, reachability)
// still use the statement span. the one remaining coarseness is per-`PathSeg`: a whole dotted
// path shares one span, so `params.b.c` blames the path, not the `b` segment — a future
// refinement.

mod functions;
mod reachability;
mod scope;
mod types;

use runinator_models::providers::ProviderMetadata;
use runinator_rexrap_syntax::ast::{Block, Document, Stmt, StmtKind};
use runinator_rexrap_syntax::errors::Span;

use crate::{TypePolicy, WorkflowSignature};

mod severity;
pub use self::severity::Severity;

/// a single semantic finding anchored to a source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub severity: Severity,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn error(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            severity: Severity::Error,
            message: message.into(),
        }
    }

    pub(crate) fn warning(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            severity: Severity::Warning,
            message: message.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// render this diagnostic against the source as a caret snippet.
    pub fn render(&self, src: &str) -> String {
        let label = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        runinator_rexrap_syntax::errors::render_snippet(src, self.span, label, &self.message)
    }
}

/// run every semantic pass and collect their diagnostics in priority order.
pub fn analyze(document: &Document) -> Vec<Diagnostic> {
    analyze_with_providers(document, &[])
}

/// run semantic analysis with provider metadata for action result typing.
pub fn analyze_with_providers(
    document: &Document,
    providers: &[ProviderMetadata],
) -> Vec<Diagnostic> {
    analyze_with_options(document, providers, TypePolicy::Strict, &[])
}

pub fn analyze_with_options(
    document: &Document,
    providers: &[ProviderMetadata],
    type_policy: TypePolicy,
    workflow_signatures: &[WorkflowSignature],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // pass 0: validate top-level `fn` definitions (duplicates, pure bodies, recursion annotations).
    functions::analyze(&document.functions, providers, &mut diagnostics);
    // pass 1+2: build the label table, then resolve references and scopes against it.
    for workflow in &document.workflows {
        scope::analyze(workflow, &document.functions, providers, &mut diagnostics);
        // pass 3: type-check expressions, conditions, and `let` annotations.
        types::analyze(
            workflow,
            providers,
            type_policy,
            workflow_signatures,
            &mut diagnostics,
        );
        // pass 4: flag structurally unreachable statements (warnings only).
        reachability::analyze(workflow, &mut diagnostics);
    }

    diagnostics
}

/// the first error-severity diagnostic, if any. warnings are ignored.
pub fn first_error(diagnostics: &[Diagnostic]) -> Option<&Diagnostic> {
    diagnostics.iter().find(|diagnostic| diagnostic.is_error())
}

/// the referenceable node id for a statement: an explicit id wins over the let label.
pub(super) fn effective_id(stmt: &Stmt) -> Option<&str> {
    stmt.annotations.id.as_deref().or(stmt.label.as_deref())
}

/// the nested statement blocks owned by a control statement (empty for leaves).
pub(super) fn child_blocks(kind: &StmtKind) -> Vec<&Block> {
    kind.child_blocks()
}
