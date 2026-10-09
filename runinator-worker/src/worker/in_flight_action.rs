#[allow(unused_imports)]
use super::*;

/// One provider effect tracked so an effect-scoped control can stop or interact with it.
#[derive(Clone)]
pub(crate) struct InFlightAction {
    pub(crate) token: CancellationToken,
    pub(crate) canceled_by_control: Arc<AtomicBool>,
    pub(crate) terminal: Sender<ProviderTerminalControl>,
}

impl InFlightAction {
    /// The executor cancels timed-out work locally; that result must still settle durably.
    pub fn should_redeliver(&self, outcome: runinator_models::runs::RunStatus) -> bool {
        outcome != runinator_models::runs::RunStatus::TimedOut
            && self.token.is_cancelled()
            && !self.canceled_by_control.load(Ordering::Acquire)
    }
}
