use crate::{
    error::{CommandError, CommandResult},
    types::DiagnosticSummary,
};
use runinator_rexrap::Severity;

#[tauri::command]
pub async fn analyze_dev_pack(
    source: String,
    source_path: Option<String>,
    document: Option<String>,
) -> CommandResult<Vec<DiagnosticSummary>> {
    tokio::task::spawn_blocking(move || analyze(source, source_path, document))
        .await
        .map_err(|error| CommandError::Unexpected(error.to_string()))?
}

fn analyze(
    source: String,
    source_path: Option<String>,
    document: Option<String>,
) -> CommandResult<Vec<DiagnosticSummary>> {
    if document.as_deref() == Some("pipeline") {
        return match runinator_rexrap::parse_pipeline_str(&source) {
            Ok(_) => Ok(Vec::new()),
            Err(error) => Ok(vec![rexrap_error_to_summary(error, &source)]),
        };
    }
    let providers = runinator_provider_catalog::metadata();
    let workflow_signatures = source_path
        .as_deref()
        .map(std::path::Path::new)
        .map(|path| crate::pack_dev::rexrap_context_workflow_signatures(path, Some(&source)))
        .transpose()?
        .unwrap_or_default();
    // a parse failure is itself a finding, so surface it as a diagnostic instead of an error.
    let diagnostics = match runinator_rexrap::analyze_source_with_options(
        &source,
        &providers,
        runinator_rexrap::TypePolicy::Strict,
        &workflow_signatures,
    ) {
        Ok(diagnostics) => diagnostics,
        Err(err) => return Ok(vec![rexrap_error_to_summary(err, &source)]),
    };
    let summaries = diagnostics
        .into_iter()
        .map(|diagnostic| {
            let (line, column) = diagnostic.span.line_col(&source);
            let severity = match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            DiagnosticSummary {
                start: diagnostic.span.start,
                end: diagnostic.span.end,
                line,
                column,
                severity: severity.to_string(),
                message: diagnostic.message,
            }
        })
        .collect();
    Ok(summaries)
}

/// flatten a `RexRapError` into a single error diagnostic anchored to its span when it has one.
fn rexrap_error_to_summary(err: runinator_rexrap::RexRapError, source: &str) -> DiagnosticSummary {
    use runinator_rexrap::RexRapError;
    let span = match &err {
        RexRapError::Syntax { span, .. } | RexRapError::Semantic { span, .. } => Some(*span),
        _ => None,
    };
    let (start, end, line, column) = match span {
        Some(span) => {
            let (line, column) = span.line_col(source);
            (span.start, span.end, line, column)
        }
        None => (0, 0, 1, 1),
    };
    DiagnosticSummary {
        start,
        end,
        line,
        column,
        severity: "error".to_string(),
        message: err.to_string(),
    }
}
