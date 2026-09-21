#[allow(unused_imports)]
use super::*;

/// One provider effect tracked so an effect-scoped control can stop or interact with it.
#[derive(Clone)]
pub(crate) struct InFlightAction {
    pub(crate) token: CancellationToken,
    pub(crate) canceled_by_control: Arc<AtomicBool>,
    pub(crate) terminal: Sender<ProviderTerminalControl>,
}
