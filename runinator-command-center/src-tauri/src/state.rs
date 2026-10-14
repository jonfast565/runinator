use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tokio::sync::RwLock;

#[derive(Clone)]
pub struct CommandCenterState {
    pub service_url: Arc<RwLock<Option<String>>>,
    pub discovery_started: Arc<AtomicBool>,
}

impl CommandCenterState {
    pub fn new() -> Self {
        Self {
            service_url: Arc::new(RwLock::new(None)),
            discovery_started: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn mark_discovery_started(&self) -> bool {
        self.discovery_started.swap(true, Ordering::SeqCst)
    }
}
