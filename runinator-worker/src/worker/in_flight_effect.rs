use super::{InFlightAction, InFlightEffects};
use runinator_models::runs::ProviderTerminalControl;
use std::sync::{Arc, mpsc::Receiver};
use uuid::Uuid;

/// Abandoned futures cancel their blocking work and release their registration.
pub(crate) struct InFlightEffect {
    pub(super) registry: Arc<InFlightEffects>,
    pub(super) effect_id: Uuid,
    pub action: InFlightAction,
    pub(super) terminal: Option<Receiver<ProviderTerminalControl>>,
    pub(super) completed: bool,
}

impl InFlightEffect {
    pub fn take_terminal(&mut self) -> Receiver<ProviderTerminalControl> {
        self.terminal
            .take()
            .expect("terminal receiver already taken")
    }

    pub fn finish(mut self) -> InFlightAction {
        self.completed = true;
        self.action.clone()
    }
}

impl Drop for InFlightEffect {
    fn drop(&mut self) {
        self.registry.remove(self.effect_id);
        if !self.completed {
            self.action.token.cancel();
        }
    }
}
