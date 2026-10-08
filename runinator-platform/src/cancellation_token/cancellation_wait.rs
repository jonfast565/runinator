use super::CancellationState;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, atomic::Ordering},
    task::{Context, Poll},
};

pub(super) struct CancellationWait {
    pub(super) state: Arc<CancellationState>,
    pub(super) waiter_id: Option<u64>,
}

impl Future for CancellationWait {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        let mut waiters = this
            .state
            .waiters
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Check under the registry lock so cancel either sees this waiter or is already visible.
        if this.state.cancelled.load(Ordering::SeqCst) {
            return Poll::Ready(());
        }
        if let Some(id) = this.waiter_id {
            if let Some((_, waker)) = waiters.iter_mut().find(|(waiter_id, _)| *waiter_id == id) {
                if !waker.will_wake(context.waker()) {
                    *waker = context.waker().clone();
                }
            }
        } else {
            let id = this.state.next_waiter_id.fetch_add(1, Ordering::Relaxed);
            this.waiter_id = Some(id);
            waiters.push((id, context.waker().clone()));
        }
        Poll::Pending
    }
}

impl Drop for CancellationWait {
    fn drop(&mut self) {
        let Some(id) = self.waiter_id else {
            return;
        };
        self.state
            .waiters
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|(waiter_id, _)| *waiter_id != id);
    }
}
