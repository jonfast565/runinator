use runinator_models::{runs::ProviderExecutionEvent, value::Value};
use runinator_plugin::provider::ProviderEventSink;

pub(crate) fn progress(sink: Option<&dyn ProviderEventSink>, kind: &str, payload: Value) {
    if let Some(sink) = sink {
        sink.emit(ProviderExecutionEvent::Progress {
            kind: kind.into(),
            payload,
        });
    }
}

pub(crate) fn chunk(sink: Option<&dyn ProviderEventSink>, stream: &str, content: String) {
    if let Some(sink) = sink {
        sink.emit(ProviderExecutionEvent::Chunk {
            stream: stream.into(),
            content,
        });
    }
}
