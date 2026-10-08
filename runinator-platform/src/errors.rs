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

pub const HTTP_HEADER_NAME: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI603",
    "utilities.http.header.name",
    "Invalid HTTP header name",
);
pub const HTTP_HEADER_VALUE: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI604",
    "utilities.http.header.value",
    "Invalid HTTP header value",
);
pub const HTTP_BODY: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI605",
    "utilities.http.body",
    "Could not encode or decode HTTP body",
);
pub const HTTP_REQUEST: ErrorDescriptor =
    ErrorDescriptor::new("RUNI606", "utilities.http.request", "HTTP request failed");
pub const HTTP_RESPONSE_READ: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI607",
    "utilities.http.response.read",
    "Could not read HTTP response",
);
pub const HTTP_RESPONSE_LIMIT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI608",
    "utilities.http.response.limit",
    "HTTP response exceeded its limit",
);

pub const PROCESS_SPAWN: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI609",
    "utilities.process.spawn",
    "Could not start process",
);
pub const PROCESS_IO: ErrorDescriptor =
    ErrorDescriptor::new("RUNI610", "utilities.process.io", "Process I/O failed");
pub const PROCESS_CANCELED: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI611",
    "utilities.process.canceled",
    "Process was canceled",
);
pub const PROCESS_TIMEOUT: ErrorDescriptor =
    ErrorDescriptor::new("RUNI612", "utilities.process.timeout", "Process timed out");
pub const FILE_IO: ErrorDescriptor =
    ErrorDescriptor::new("RUNI613", "utilities.file.io", "File I/O failed");
pub const FILE_PARENT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI614",
    "utilities.file.parent",
    "File path has no parent",
);
pub const FILE_LIMIT: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI615",
    "utilities.file.limit",
    "File exceeded its read limit",
);
pub const FILE_TRUNCATED: ErrorDescriptor =
    ErrorDescriptor::new("RUNI616", "utilities.file.truncated", "File was truncated");
pub const FILE_OFFSET: ErrorDescriptor =
    ErrorDescriptor::new("RUNI617", "utilities.file.offset", "File offset overflow");

pub const FILE_BOUNDARY: ErrorDescriptor = ErrorDescriptor::new(
    "RUNI618",
    "utilities.file.boundary",
    "Path escapes the configured root",
);

pub const DICTIONARY: &[ErrorDescriptor] = &[
    FFI_NULL_STRING,
    CWD_EXECUTABLE_PARENT_MISSING,
    HTTP_HEADER_NAME,
    HTTP_HEADER_VALUE,
    HTTP_BODY,
    HTTP_REQUEST,
    HTTP_RESPONSE_READ,
    HTTP_RESPONSE_LIMIT,
    PROCESS_SPAWN,
    PROCESS_IO,
    PROCESS_CANCELED,
    PROCESS_TIMEOUT,
    FILE_IO,
    FILE_PARENT,
    FILE_LIMIT,
    FILE_TRUNCATED,
    FILE_OFFSET,
    FILE_BOUNDARY,
];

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
