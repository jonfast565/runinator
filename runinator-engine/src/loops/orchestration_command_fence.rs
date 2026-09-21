#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OrchestrationCommandFence {
    Execute,
    Retry,
    Stale(&'static str),
}
