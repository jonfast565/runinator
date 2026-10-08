use std::sync::{Arc, atomic::Ordering};

mod cancellation_state;
use cancellation_state::CancellationState;
mod cancellation_wait;
use cancellation_wait::CancellationWait;

#[derive(Clone, Default)]
pub struct CancellationToken(Arc<CancellationState>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        if self.0.cancelled.swap(true, Ordering::SeqCst) {
            return;
        }
        let waiters = {
            let mut waiters = self
                .0
                .waiters
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            std::mem::take(&mut *waiters)
        };
        // Wake outside the registry lock: an executor may immediately poll the future again.
        for (_, waker) in waiters {
            waker.wake();
        }
    }

    /// Wait for the same sticky cancellation observed by blocking/native code.
    pub async fn cancelled(&self) {
        CancellationWait {
            state: self.0.clone(),
            waiter_id: None,
        }
        .await;
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
#[path = "cancellation_token_tests.rs"]
mod tests;
