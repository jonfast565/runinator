//! Optional process telemetry consumed by hosts without coupling services to presentation.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};
mod runtime_event;
pub use runtime_event::RuntimeEvent;
mod runtime_event_sink;
pub use runtime_event_sink::RuntimeEventSink;

static SINK: OnceLock<Arc<dyn RuntimeEventSink>> = OnceLock::new();

/// Install the host's process telemetry destination before starting services.
pub fn install_sink(sink: Arc<dyn RuntimeEventSink>) {
    let _ = SINK.set(sink);
}

fn publish(event: RuntimeEvent) {
    if let Some(sink) = SINK.get() {
        sink.handle(event);
    }
}

pub fn register(component: &'static str, details: impl IntoIterator<Item = String>) {
    if SINK.get().is_some() {
        publish(RuntimeEvent::Register {
            component,
            details: details.into_iter().collect(),
        });
    }
}
pub fn activity(component: &'static str, what: impl Into<String>, expected: Option<Duration>) {
    if SINK.get().is_some() {
        publish(RuntimeEvent::Activity {
            component,
            what: what.into(),
            expected,
        });
    }
}
pub fn counter(component: &'static str, name: &'static str, amount: u64) {
    publish(RuntimeEvent::Counter {
        component,
        name,
        amount,
    });
}
pub fn gauge(component: &'static str, name: &'static str, value: i64) {
    publish(RuntimeEvent::Gauge {
        component,
        name,
        value,
    });
}
