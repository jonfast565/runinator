//! the `CONSOLE` error dictionary.

use runinator_platform::errors::EngineErrors;
use runinator_platform::errors::ErrorDescriptor;

pub type Result<T> = std::result::Result<T, ConsoleError>;

mod console_error;
pub use self::console_error::ConsoleError;

pub const UNPARSEABLE: ErrorDescriptor =
    ErrorDescriptor::new("CONSOLE001", "console.unparseable", "Cell does not parse");
pub const UNCOMPILABLE: ErrorDescriptor = ErrorDescriptor::new(
    "CONSOLE002",
    "console.uncompilable",
    "Cell cannot be compiled",
);
pub const EMPTY: ErrorDescriptor =
    ErrorDescriptor::new("CONSOLE003", "console.empty", "Cell is empty");

pub const DICTIONARY: &[ErrorDescriptor] = &[UNPARSEABLE, UNCOMPILABLE, EMPTY];

/// console classifier error dictionary.
///
/// exposed so a binary can reference the codes by path; nothing constructs it.
#[allow(dead_code)]
pub struct ConsoleErrorCatalog;

impl EngineErrors for ConsoleErrorCatalog {
    fn error_dictionary() -> &'static [ErrorDescriptor] {
        DICTIONARY
    }
}
