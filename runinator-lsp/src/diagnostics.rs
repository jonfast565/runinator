//! compute lsp diagnostics for a rexrap document by reusing the rexrap crate's analyzer and compiler.

use std::path::Path;

use runinator_rexrap::{
    Diagnostic as RexRapDiagnostic, RexRapError, Severity, analyze_source_with_options,
    compile_str_with_diagnostics,
};
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString};

use crate::metadata::MetadataSnapshot;
use crate::position::{span_to_range, whole_document_range};

/// analyze `text` and, when `check_lowering` is set (on save), also attempt a full compile to
/// surface lowering/validation errors that analysis alone does not catch.
pub fn compute(
    text: &str,
    path: Option<&Path>,
    check_lowering: bool,
    metadata: &MetadataSnapshot,
) -> Vec<Diagnostic> {
    let mut options = metadata.compile_options();
    let providers = match options.all_providers() {
        Ok(providers) => providers,
        Err(error) => {
            return vec![from_error(
                text,
                &RexRapError::Validation(error.to_string()),
            )];
        }
    };
    let workflow_signatures = path
        .and_then(|path| {
            runinator_pack::source::rexrap_context_workflow_signatures(path, Some(text)).ok()
        })
        .unwrap_or_default();
    match analyze_source_with_options(
        text,
        &providers,
        runinator_rexrap::TypePolicy::Strict,
        &workflow_signatures,
    ) {
        Ok(diagnostics) => {
            let mut out: Vec<Diagnostic> =
                diagnostics.iter().map(|d| from_rexrap(text, d)).collect();
            if check_lowering {
                options.enabled = true;
                options.source_dir = path.and_then(Path::parent).map(Path::to_path_buf);
                options.workflow_signatures = workflow_signatures;
                if let Err(err) = compile_str_with_diagnostics(text, &options) {
                    out.push(from_error(text, &err));
                }
            }
            out
        }
        Err(err) => vec![from_error(text, &err)],
    }
}

fn from_rexrap(text: &str, diagnostic: &RexRapDiagnostic) -> Diagnostic {
    Diagnostic {
        range: span_to_range(text, diagnostic.span),
        severity: Some(match diagnostic.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
        }),
        source: Some("rexrap".to_string()),
        message: diagnostic.message.clone(),
        ..Default::default()
    }
}

fn from_error(text: &str, error: &RexRapError) -> Diagnostic {
    let (range, code) = match error {
        RexRapError::Syntax { span, .. } => (span_to_range(text, *span), "REXRAP002"),
        RexRapError::Semantic { span, .. } => (span_to_range(text, *span), "REXRAP003"),
        // REXRAP001 now carries the position pest rejected at, so the most common authoring error
        // underlines the offending token instead of the whole document.
        RexRapError::Parse {
            span: Some(span), ..
        } => (span_to_range(text, *span), "REXRAP001"),
        RexRapError::Parse { span: None, .. } => (whole_document_range(text), "REXRAP001"),
        RexRapError::Lower(_) => (whole_document_range(text), "REXRAP004"),
        RexRapError::Validation(_) => (whole_document_range(text), "REXRAP005"),
        RexRapError::Decompile(_) => (whole_document_range(text), "REXRAP006"),
    };
    Diagnostic {
        range,
        severity: Some(DiagnosticSeverity::ERROR),
        code: Some(NumberOrString::String(code.to_string())),
        source: Some("rexrap".to_string()),
        message: error.to_string(),
        ..Default::default()
    }
}
