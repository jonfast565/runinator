//! Provider event schema adapter for platform process output.
use runinator_platform::process_capture::ProcessEventSink;
use runinator_plugin::provider::ProviderEventSink;
use std::sync::Arc;
mod provider_process_event_sink;
use provider_process_event_sink::ProviderProcessEventSink;
pub fn adapt(sink: Option<Arc<dyn ProviderEventSink>>) -> Option<Arc<dyn ProcessEventSink>> {
    sink.map(|sink| Arc::new(ProviderProcessEventSink(sink)) as Arc<dyn ProcessEventSink>)
}
