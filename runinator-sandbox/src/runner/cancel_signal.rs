/// polled while a container runs to decide whether to abort it.
///
/// a plain `Fn() -> bool` satisfies this trait without a caller-specific cancellation dependency.
pub trait CancelSignal: Send + Sync {
    fn is_cancelled(&self) -> bool;
}

impl<F> CancelSignal for F
where
    F: Fn() -> bool + Send + Sync,
{
    fn is_cancelled(&self) -> bool {
        self()
    }
}
