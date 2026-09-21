//! observer hook for worker-loop activity. an embedding host (e.g. the desktop agent's status
//! console) implements [`WorkerEventSink`] to surface what the loop is processing as it happens;
//! the standalone binary uses [`NoopEventSink`] since tracing already covers it there.

use runinator_comm::ControlKind;
use uuid::Uuid;

mod action_outcome;
pub use self::action_outcome::ActionOutcome;

mod worker_event;
pub use self::worker_event::WorkerEvent;

/// observer for [`WorkerEvent`]s. implementations must be cheap and non-blocking: events are
/// emitted inline from the worker loops.

/// default sink that ignores every event.
// let embedding hosts pass a plain closure instead of defining a sink type.
mod worker_event_sink;
pub use worker_event_sink::WorkerEventSink;

mod noop_event_sink;
pub use noop_event_sink::NoopEventSink;
