use super::RuntimeEvent;

/// Host-owned telemetry observer; callbacks must remain nonblocking.
pub trait RuntimeEventSink: Send + Sync {
    fn handle(&self, event: RuntimeEvent);
}
