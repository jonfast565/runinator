use std::time::{Duration, Instant};

pub(super) struct Leased<T> {
    pub(super) delivery: T,
    pub(super) leased_until: Instant,
}

impl<T: Clone> Leased<T> {
    pub(super) fn new(delivery: &T, lease_duration: Duration) -> Self {
        Self {
            delivery: delivery.clone(),
            leased_until: Instant::now() + lease_duration,
        }
    }
}
