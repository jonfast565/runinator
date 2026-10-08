//! the rexrap console: a notebook of cells evaluated against a shared, persisted scope.
//!
//! the console is not a second language or a second runtime. a cell is a fragment of the same REXRAP a
//! workflow is written in, and it is answered one of two ways: a pure fragment is evaluated in
//! process, and anything else becomes a scratch workflow run. that split is the whole design — see
//! `runinator-console` for the decision and `repository/console.rs` for what it does with it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::required_text;

use crate::value::Value;

mod console_cell_kind;
pub use self::console_cell_kind::ConsoleCellKind;

mod console_cell_status;
pub use self::console_cell_status::ConsoleCellStatus;

/// the reserved workflow-name prefix a console scratch workflow carries.
pub const CONSOLE_WORKFLOW_PREFIX: &str = "console.";

/// the `metadata.managed_by` value a console scratch workflow carries, so it is filtered out of the
/// workflow list the same way a function adapter is.
pub const CONSOLE_MANAGED_BY: &str = "console";

mod console_session;
pub use console_session::ConsoleSession;

mod console_cell;
pub use console_cell::ConsoleCell;

mod console_binding;
pub use console_binding::ConsoleBinding;

mod console_function;
pub use console_function::ConsoleFunction;

mod new_console_function;
pub use new_console_function::NewConsoleFunction;

mod console_session_detail;
pub use console_session_detail::ConsoleSessionDetail;

mod new_console_cell;
pub use new_console_cell::NewConsoleCell;
