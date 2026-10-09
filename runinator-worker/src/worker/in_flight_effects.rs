use super::{InFlightAction, in_flight_effect::InFlightEffect};
use runinator_platform::cancellation_token::CancellationToken;
use std::{
    collections::{HashMap, hash_map::Entry},
    sync::{Arc, Mutex, atomic::AtomicBool, mpsc},
};
use uuid::Uuid;

/// Owns effect registration; no registry lock is held while awaiting I/O.
#[derive(Default)]
pub(crate) struct InFlightEffects {
    effects: Mutex<HashMap<Uuid, InFlightAction>>,
}

impl InFlightEffects {
    pub fn register(self: &Arc<Self>, effect_id: Uuid) -> Option<InFlightEffect> {
        let mut effects = self
            .effects
            .lock()
            .expect("in-flight effects lock poisoned");
        let Entry::Vacant(entry) = effects.entry(effect_id) else {
            return None;
        };
        let (terminal, receiver) = mpsc::channel();
        let action = InFlightAction {
            token: CancellationToken::new(),
            canceled_by_control: Arc::new(AtomicBool::new(false)),
            terminal,
        };
        entry.insert(action.clone());
        Some(InFlightEffect {
            registry: self.clone(),
            effect_id,
            action,
            terminal: Some(receiver),
            completed: false,
        })
    }

    pub fn get(&self, id: Uuid) -> Option<InFlightAction> {
        self.effects
            .lock()
            .expect("in-flight effects lock poisoned")
            .get(&id)
            .cloned()
    }

    pub fn snapshot(&self) -> Vec<InFlightAction> {
        self.effects
            .lock()
            .expect("in-flight effects lock poisoned")
            .values()
            .cloned()
            .collect()
    }

    pub(super) fn remove(&self, id: Uuid) {
        self.effects
            .lock()
            .expect("in-flight effects lock poisoned")
            .remove(&id);
    }
}

#[cfg(test)]
#[path = "in_flight_effects_tests.rs"]
mod tests;
