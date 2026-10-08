//! the backend-agnostic seam: what it means to run a container.

mod stream;
pub use stream::Stream;

mod line_sink;
pub use line_sink::LineSink;

mod cancel_signal;
pub use cancel_signal::CancelSignal;

mod container_runner;
pub use container_runner::ContainerRunner;

/// a signal that never fires, for callers with nothing to cancel.
pub fn never_cancelled() -> impl CancelSignal {
    || false
}
