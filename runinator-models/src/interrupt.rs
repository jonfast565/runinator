// interrupts: suspend one thread of control, run a handler region on a second cursor in the same
// run, then return control to the suspended thread.
//
// an interrupt is a side-channel. the handler shares the run's context and decides how the
// suspended thread proceeds, but it cannot end the run — anything that settles a run travels
// through the interrupted thread's own graph edges. see `InterruptMode` for the four decisions.

use serde::{Deserialize, Serialize};

mod interrupt_source;
pub use self::interrupt_source::InterruptSource;

mod interrupt_mode;
pub use self::interrupt_mode::InterruptMode;

fn interrupt_enabled() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

/// the key recorded on a cursor once an interrupt has fired at a position, so a plain `resume`
/// does not immediately re-raise the same interrupt against the same node run.
///
/// scoped by `attempt`, not just the node run id: a retry reuses one row across every attempt, so a
/// node-run-id-only key would dedupe every attempt after the first against the retry it fired for.
mod interrupt_declaration;
pub use interrupt_declaration::InterruptDeclaration;
