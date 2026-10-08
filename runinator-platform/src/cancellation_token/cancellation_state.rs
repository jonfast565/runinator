use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64},
    },
    task::Waker,
};

#[derive(Default)]
pub(super) struct CancellationState {
    pub(super) cancelled: AtomicBool,
    pub(super) next_waiter_id: AtomicU64,
    pub(super) waiters: Mutex<Vec<(u64, Waker)>>,
}
