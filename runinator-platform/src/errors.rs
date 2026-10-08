use std::fmt;

pub type SendableError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// pulls a stable numbered error code (e.g. "BROKER005") out of an arbitrary error for use as a
/// structured log field. tries a direct downcast to [`RuntimeError`] first (built via
/// [`ErrorDescriptor::error`]/[`ErrorDescriptor::bare`]); otherwise falls back to scanning the
/// rendered message for a code-shaped token, which covers `thiserror` enums that bake their code
/// directly into the `#[error(...)]` string (e.g. `"BROKER005 - ..."`).
pub fn extract_error_code(err: &(dyn std::error::Error + 'static)) -> Option<String> {
    if let Some(runtime_err) = err.downcast_ref::<RuntimeError>() {
        return runtime_err.numbered_code().map(str::to_string);
    }
    scan_for_code_token(&err.to_string())
}

/// like [`extract_error_code`], but returns `"UNKNOWN"` instead of `None` for the common case of
/// attaching an `error_code` structured log field in one expression.
pub fn error_code_or_unknown(err: &(dyn std::error::Error + 'static)) -> String {
    extract_error_code(err).unwrap_or_else(|| "UNKNOWN".to_string())
}

fn scan_for_code_token(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|token| is_code_token(token))
        .map(|token| token.to_string())
}

fn is_code_token(token: &str) -> bool {
    let Some(split_at) = token.find(|c: char| c.is_ascii_digit()) else {
        return false;
    };
    let (letters, digits) = token.split_at(split_at);
    letters.len() >= 2
        && digits.len() >= 2
        && letters.chars().all(|c| c.is_ascii_uppercase())
        && digits.chars().all(|c| c.is_ascii_digit())
}

/// exposes a provider's full error dictionary for documentation and lookup.

/// exposes an engine crate's full error dictionary for documentation and lookup.
/// the engine counterpart to [`ProviderErrors`]; entries share the `RUNI` prefix
/// with per-crate number ranges.
mod runtime_error;
pub use runtime_error::RuntimeError;
mod error_descriptor;
pub use error_descriptor::ErrorDescriptor;
mod provider_errors;
pub use provider_errors::ProviderErrors;
mod engine_errors;
pub use engine_errors::EngineErrors;

/// boxes an error without changing its concrete identity.
pub fn to_sendable<E: std::error::Error + Send + Sync + 'static>(error: E) -> SendableError {
    Box::new(error)
}

// numbered error dictionary for platform support (RUNI6xx). The existing identifiers remain
// stable because plugin and process-boundary failures may already be stored or reported by code.

pub const FFI_NULL_STRING: ErrorDescriptor =
    ErrorDescriptor::new("RUNI601", "ffi.null_string", "FFI string pointer was null");
pub const CWD_EXECUTABLE_PARENT_MISSING: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI602",
    "utilities.cwd.executable_parent_missing",
    "Executable path has no parent directory",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[FFI_NULL_STRING, CWD_EXECUTABLE_PARENT_MISSING];

/// Platform-support error dictionary.
pub struct UtilitiesErrors;

impl EngineErrors for UtilitiesErrors {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}

#[cfg(test)]
#[path = "errors_tests.rs"]
mod tests;
